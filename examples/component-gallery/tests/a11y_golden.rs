//! Accessibility golden tests: compare the AccessKit tree of every gallery
//! section with checked-in JSON snapshots.
//!
//! Update with `UPDATE_A11Y_GOLDEN=1 cargo test -p component-gallery --test a11y_golden`.

use std::path::PathBuf;

use egui_kittest::kittest::NodeT;
use egui_kittest::Harness;

const SECTIONS: [(usize, &str); 10] = [
    (0, "overview"),
    (1, "tokens"),
    (2, "buttons"),
    (3, "inputs"),
    (4, "navigation"),
    (5, "data"),
    (6, "layout"),
    (7, "shell"),
    (8, "overlays"),
    (9, "chrome"),
];

fn harness_for(section: usize) -> Harness<'static, ()> {
    let mut app: Option<component_gallery::Gallery> = None;
    Harness::builder()
        .with_size([1240.0, 860.0])
        .build_ui(move |ui| {
            let app = app.get_or_insert_with(|| {
                let mut gallery = component_gallery::Gallery::new_headless(ui.ctx());
                gallery.set_section(section);
                gallery
            });
            app.show_ui(ui);
        })
}

/// Shortcut glyphs differ by OS. Goldens store one platform-neutral form.
fn normalize_shortcuts(text: &str) -> String {
    text.replace("Ctrl+Shift+", "Mod+Shift+")
        .replace("Ctrl+Alt+", "Mod+Alt+")
        .replace("Ctrl+", "Mod+")
        .replace("⌘⇧", "Mod+Shift+")
        .replace("⌘⌥", "Mod+Alt+")
        .replace('⌘', "Mod+")
        .replace('⌥', "Alt+")
        .replace('⇧', "Shift+")
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

fn walk(node: &egui_kittest::Node<'_>, out: &mut String) {
    let node_ref = node.accesskit_node();
    let label = normalize_shortcuts(&node_ref.label().unwrap_or_default());
    let value = normalize_shortcuts(&node_ref.value().unwrap_or_default());
    if !label.is_empty() || !value.is_empty() {
        out.push_str(&format!(
            "{{\"role\":\"{:?}\",\"label\":\"{}\",\"value\":\"{}\",\"selected\":{}}}\n",
            node_ref.role(),
            escape(&label),
            escape(&value),
            node_ref.is_selected().unwrap_or(false)
        ));
    }
    for child in node.children() {
        walk(&child, out);
    }
}

fn snapshot(harness: &Harness<'static, ()>) -> String {
    let mut out = String::new();
    walk(&harness.root(), &mut out);
    out
}

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/a11y/golden")
}

#[test]
fn a11y_golden() {
    let update = std::env::var("UPDATE_A11Y_GOLDEN").is_ok();
    let dir = golden_dir();
    std::fs::create_dir_all(&dir).expect("create golden dir");

    let mut failures = Vec::new();
    for (section, name) in SECTIONS {
        let mut harness = harness_for(section);
        harness.run_steps(4);
        let actual = snapshot(&harness);
        let path = dir.join(format!("{name}.json"));
        if update {
            std::fs::write(&path, &actual).expect("write golden");
            continue;
        }
        let expected = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        if expected != actual {
            failures.push(format!("section `{name}` differs from {}", path.display()));
        }
    }

    assert!(
        failures.is_empty(),
        "a11y golden mismatches:\n{}\nRun with UPDATE_A11Y_GOLDEN=1 to refresh.",
        failures.join("\n")
    );
}
