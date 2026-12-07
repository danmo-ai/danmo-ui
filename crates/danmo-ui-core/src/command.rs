//! Commands and fuzzy search behind the command palette and menus.

use std::borrow::Cow;

use egui::Key;

use crate::keybinding::Keybinding;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommandId(pub Cow<'static, str>);

impl CommandId {
    pub fn new(id: impl Into<Cow<'static, str>>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&'static str> for CommandId {
    fn from(value: &'static str) -> Self {
        Self(Cow::Borrowed(value))
    }
}

impl From<String> for CommandId {
    fn from(value: String) -> Self {
        Self(Cow::Owned(value))
    }
}

impl std::fmt::Display for CommandId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A user-invokable action.
#[derive(Clone, Debug)]
pub struct Command {
    pub id: CommandId,
    pub title: String,
    /// Optional grouping label in the palette ("会话", "文件", "设置").
    pub category: Option<String>,
    /// Extra search terms (English aliases, alternate names).
    pub keywords: Vec<String>,
    pub shortcut: Option<Keybinding>,
    pub enabled: bool,
}

impl Command {
    pub fn new(id: impl Into<CommandId>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            category: None,
            keywords: Vec::new(),
            shortcut: None,
            enabled: true,
        }
    }

    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.category = Some(category.into());
        self
    }

    pub fn keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keywords.push(keyword.into());
        self
    }

    pub fn shortcut(mut self, shortcut: Keybinding) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn palette_shortcut(mut self) -> Self {
        self.shortcut = Some(Keybinding::key(Key::K).command());
        self
    }

    /// Search score: 0 when the query does not match. Higher is better.
    pub fn score(&self, query: &str) -> Option<i32> {
        if query.trim().is_empty() {
            return Some(0);
        }
        let mut best = fuzzy_score(query, &self.title);
        if let Some(category) = &self.category {
            best = best.max(fuzzy_score(query, category).map(|s| s - 20));
        }
        for keyword in &self.keywords {
            best = best.max(fuzzy_score(query, keyword).map(|s| s - 10));
        }
        best
    }
}

/// A registry preserves insertion order and rejects duplicate ids.
#[derive(Clone, Debug, Default)]
pub struct CommandRegistry {
    commands: Vec<Command>,
}

impl CommandRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, command: Command) -> &mut Self {
        if let Some(existing) = self.commands.iter_mut().find(|c| c.id == command.id) {
            *existing = command;
        } else {
            self.commands.push(command);
        }
        self
    }

    pub fn extend(&mut self, commands: impl IntoIterator<Item = Command>) -> &mut Self {
        for command in commands {
            self.register(command);
        }
        self
    }

    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    pub fn get(&self, id: &CommandId) -> Option<&Command> {
        self.commands.iter().find(|c| &c.id == id)
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Commands ordered by fuzzy score, stable within equal scores.
    pub fn search(&self, query: &str) -> Vec<&Command> {
        let mut scored: Vec<(usize, i32, &Command)> = self
            .commands
            .iter()
            .enumerate()
            .filter_map(|(index, command)| {
                if !command.enabled {
                    return None;
                }
                command.score(query).map(|score| (index, score, command))
            })
            .collect();
        scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        scored.into_iter().map(|(_, _, command)| command).collect()
    }
}

/// Subsequence fuzzy matcher with bonuses for word starts, consecutive runs and
/// exact prefixes. ASCII case-insensitive; CJK matches by substring.
pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let query = query.trim();
    if query.is_empty() {
        return Some(0);
    }

    let text_lower = text.to_lowercase();
    let query_lower = query.to_lowercase();

    if text_lower == query_lower {
        return Some(10_000);
    }

    let mut score = 0;
    if text_lower.starts_with(&query_lower) {
        score += 2_000;
    }
    if let Some(pos) = text_lower.find(&query_lower) {
        // Substring match beats scattered subsequence.
        score += 1_000 - pos as i32;
    } else {
        // Allow a match on initials, e.g. "gos" -> "Git: Open Settings".
        let initials: String = text_lower
            .split(|c: char| !c.is_alphanumeric())
            .filter_map(|word| word.chars().next())
            .collect();
        if !initials.is_empty() && initials.contains(&query_lower) {
            score += 500;
        }
    }

    // Subsequence walk.
    let text_chars: Vec<char> = text_lower.chars().collect();
    let query_chars: Vec<char> = query_lower.chars().collect();
    let mut qi = 0;
    let mut last_match: Option<usize> = None;
    let mut scattered = 0;
    for (index, ch) in text_chars.iter().enumerate() {
        if qi < query_chars.len() && *ch == query_chars[qi] {
            scattered += 10;
            if last_match.is_some_and(|last| last + 1 == index) {
                scattered += 15;
            }
            if index == 0 || !text_chars[index - 1].is_alphanumeric() {
                scattered += 20;
            }
            if *ch == query_chars[qi] && ch.is_uppercase() {
                scattered += 5;
            }
            last_match = Some(index);
            qi += 1;
        }
    }

    if qi != query_chars.len() {
        return None;
    }
    Some(score + scattered - text_chars.len() as i32 / 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> CommandRegistry {
        let mut registry = CommandRegistry::new();
        registry
            .register(Command::new("session.new", "新建会话").keyword("new session"))
            .register(Command::new("session.open", "打开会话").keyword("open session"))
            .register(Command::new("settings", "打开设置").category("设置"));
        registry
    }

    #[test]
    fn exact_prefix_ranks_first() {
        let registry = registry();
        let results = registry.search("设置");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id.as_str(), "settings");
    }

    #[test]
    fn keywords_match() {
        let registry = registry();
        let results = registry.search("session");
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn disabled_commands_are_hidden() {
        let mut registry = CommandRegistry::new();
        registry.register(Command::new("a", "Alpha").enabled(false));
        assert!(registry.search("Alpha").is_empty());
    }

    #[test]
    fn fuzzy_matches_across_words() {
        let score = fuzzy_score("gos", "Git: Open Settings");
        assert!(score.is_some(), "initials should match");
        assert!(fuzzy_score("zzz", "Git: Open Settings").is_none());
    }

    #[test]
    fn registering_same_id_replaces() {
        let mut registry = CommandRegistry::new();
        registry.register(Command::new("a", "Alpha"));
        registry.register(Command::new("a", "Beta"));
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.search("Beta")[0].title, "Beta");
    }
}
