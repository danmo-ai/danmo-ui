//! Read-only Word (docx) surface on top of BetterOffice's native DOCX engine.
//!
//! The engine parses the package, lays the document out once and keeps the
//! display list, so the page count and page sizes are known without rendering
//! and a page costs a raster rather than a whole new layout. This crate keeps a
//! text model for statistics and copy, and paints pages as egui textures.

mod engine;
mod review;

use std::collections::HashMap;

use egui::{
    Color32, CornerRadius, RichText, ScrollArea, Sense, TextureHandle, TextureOptions, Ui, Vec2,
};

use betteroffice_docx::{Document, Paragraph};

use danmo_document_core::{
    DocumentCapabilities, DocumentKind, DocumentMeta, DocumentView, EngineSnapshot, SavePolicy,
};
use danmo_ui_core::Icon;
use danmo_ui_egui::{
    menu_item, ribbon_action, ribbon_bar, ribbon_divider, ribbon_group, ribbon_toggle_enabled,
    theme, Button, ControlSize, IconButton, MenuButton, TextInput,
};

use engine::WordEngine;
use review::load as load_review;
pub use review::{revision_kind_label, WordComment, WordReview, WordRevision};

/// A4 portrait, used if the engine reports no page geometry.
const DEFAULT_ASPECT: f32 = 0.7727;

/// Rendered pages kept as GPU textures; a re-visited page renders again.
const MAX_CACHED_PAGES: usize = 32;

#[derive(Debug)]
pub struct WordError(pub String);

impl std::fmt::Display for WordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WordError {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WordRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
}

/// Run-level formatting patch applied to a character range inside a paragraph.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WordRunFormat {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub font_size: Option<f64>,
    pub color: Option<String>,
    /// `Some(Some(family))` sets the Latin / East Asian / complex-script face, `Some(None)` clears it.
    pub font_family: Option<Option<String>>,
    /// `Some(Some(points))` sets character spacing in points, `Some(None)` clears it.
    pub character_spacing: Option<Option<f64>>,
    /// `Some(Some(hex))` applies a shading fill, `Some(None)` clears it.
    pub highlight: Option<Option<String>>,
    /// Applies or clears superscript / subscript baseline.
    pub baseline: Option<WordBaseline>,
    /// Applies small caps / all caps or restores normal casing.
    pub caps: Option<WordCaps>,
    /// Applies or clears hidden text.
    pub hidden: Option<bool>,
}

/// Baseline offset for a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordBaseline {
    Normal,
    Superscript,
    Subscript,
}

/// Capitalization effect applied to a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordCaps {
    Normal,
    SmallCaps,
    AllCaps,
}

/// One paragraph style defined or implied by the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordStyleInfo {
    pub id: String,
    pub name: String,
}

/// Kind of a Word note attached to a paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordNoteKind {
    Footnote,
    Endnote,
}

impl WordNoteKind {
    fn story_type(self) -> &'static str {
        match self {
            Self::Footnote => "footnote",
            Self::Endnote => "endnote",
        }
    }

    fn reference_style(self) -> &'static str {
        match self {
            Self::Footnote => "FootnoteReference",
            Self::Endnote => "EndnoteReference",
        }
    }

    fn relation_type(self) -> &'static str {
        match self {
            Self::Footnote => {
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes"
            }
            Self::Endnote => {
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes"
            }
        }
    }

    fn target(self) -> &'static str {
        match self {
            Self::Footnote => "footnotes.xml",
            Self::Endnote => "endnotes.xml",
        }
    }

    fn ref_mark_type(self) -> &'static str {
        match self {
            Self::Footnote => "footnoteRefMark",
            Self::Endnote => "endnoteRefMark",
        }
    }

    fn ref_type(self) -> &'static str {
        match self {
            Self::Footnote => "footnoteRef",
            Self::Endnote => "endnoteRef",
        }
    }
}

/// One footnote or endnote with its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordNote {
    pub id: u32,
    pub kind: WordNoteKind,
    pub text: String,
}

/// Alignment of a Word tab stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordTabAlignment {
    Left,
    Center,
    Right,
    Decimal,
}

/// Leader line drawn to a Word tab stop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WordTabLeader {
    #[default]
    None,
    Dot,
    Hyphen,
    Underscore,
}

/// One custom tab stop on a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct WordTabStop {
    pub position: f64,
    pub alignment: WordTabAlignment,
    pub leader: WordTabLeader,
}

/// Paragraph indentation in points; a negative `first_line` is a hanging indent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WordParagraphIndent {
    pub left: f64,
    pub right: f64,
    pub first_line: f64,
}

/// Border preset for a paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordParagraphBorder {
    Box,
    Bottom,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WordBlock {
    Heading {
        level: u8,
        runs: Vec<WordRun>,
    },
    Paragraph {
        runs: Vec<WordRun>,
        bullet: Option<u8>,
    },
    Table {
        rows: Vec<Vec<Vec<WordRun>>>,
    },
    Rule,
}

impl WordBlock {
    pub fn plain_text(&self) -> String {
        match self {
            Self::Heading { runs, .. } | Self::Paragraph { runs, .. } => runs_text(runs),
            Self::Table { rows } => rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|cell| runs_text(cell))
                        .collect::<Vec<_>>()
                        .join("\t")
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Self::Rule => String::new(),
        }
    }
}

fn for_each_run(paragraph: &mut Paragraph, mut apply: impl FnMut(&mut betteroffice_docx::Run)) {
    for content in &mut paragraph.content {
        if let betteroffice_docx::ParagraphContent::Inline(node) = content {
            let betteroffice_docx::InlineNode::Run(run) = node else {
                continue;
            };
            apply(run);
        }
    }
}

fn run_text_len(run: &betteroffice_docx::Run) -> usize {
    run.content
        .iter()
        .map(|content| match content {
            betteroffice_docx::RunContent::Text { text, .. } => text.chars().count(),
            betteroffice_docx::RunContent::Tab | betteroffice_docx::RunContent::Break { .. } => 1,
            _ => 0,
        })
        .sum()
}

fn split_text_at(text: &str, chars: usize) -> (String, String) {
    let byte = text
        .char_indices()
        .nth(chars)
        .map(|(index, _)| index)
        .unwrap_or(text.len());
    (text[..byte].to_owned(), text[byte..].to_owned())
}

fn split_run_at(run: &mut betteroffice_docx::Run, local: usize) -> Option<betteroffice_docx::Run> {
    let total = run_text_len(run);
    if local >= total {
        return None;
    }
    let mut remaining = local;
    let mut prefix = Vec::new();
    let mut suffix = Vec::new();
    for content in run.content.drain(..) {
        match content {
            betteroffice_docx::RunContent::Text {
                text,
                preserve_space,
            } => {
                let count = text.chars().count();
                if remaining == 0 {
                    suffix.push(betteroffice_docx::RunContent::Text {
                        text,
                        preserve_space,
                    });
                } else if remaining >= count {
                    remaining -= count;
                    prefix.push(betteroffice_docx::RunContent::Text {
                        text,
                        preserve_space,
                    });
                } else {
                    let (left, right) = split_text_at(&text, remaining);
                    remaining = 0;
                    if !left.is_empty() {
                        prefix.push(betteroffice_docx::RunContent::Text {
                            text: left,
                            preserve_space,
                        });
                    }
                    if !right.is_empty() {
                        suffix.push(betteroffice_docx::RunContent::Text {
                            text: right,
                            preserve_space,
                        });
                    }
                }
            }
            betteroffice_docx::RunContent::Tab => {
                if remaining == 0 {
                    suffix.push(betteroffice_docx::RunContent::Tab);
                } else {
                    remaining = remaining.saturating_sub(1);
                    prefix.push(betteroffice_docx::RunContent::Tab);
                }
            }
            betteroffice_docx::RunContent::Break { break_type, clear } => {
                if remaining == 0 {
                    suffix.push(betteroffice_docx::RunContent::Break { break_type, clear });
                } else {
                    remaining = remaining.saturating_sub(1);
                    prefix.push(betteroffice_docx::RunContent::Break { break_type, clear });
                }
            }
            other => {
                if remaining == 0 {
                    suffix.push(other);
                } else {
                    prefix.push(other);
                }
            }
        }
    }
    if remaining != 0 {
        return None;
    }
    run.content = prefix;
    let mut suffix_run = run.clone();
    suffix_run.content = suffix;
    Some(suffix_run)
}

/// Ensure a paragraph content boundary at a character offset and return the
/// index of the node after that boundary.
fn split_paragraph_at(
    paragraph: &mut betteroffice_docx::Paragraph,
    position: usize,
) -> Option<usize> {
    let mut consumed = 0usize;
    let mut index = 0usize;
    while index < paragraph.content.len() {
        if consumed == position {
            return Some(index);
        }
        if let betteroffice_docx::ParagraphContent::Inline(betteroffice_docx::InlineNode::Run(
            run,
        )) = &mut paragraph.content[index]
        {
            let len = run_text_len(run);
            if position < consumed + len {
                let local = position - consumed;
                let suffix = split_run_at(run, local)?;
                paragraph.content.insert(
                    index + 1,
                    betteroffice_docx::ParagraphContent::Inline(
                        betteroffice_docx::InlineNode::Run(suffix),
                    ),
                );
                return Some(index + 1);
            }
            consumed += len;
        }
        index += 1;
    }
    (consumed == position).then_some(index)
}

fn apply_normalized_color(run: &mut betteroffice_docx::Run, rgb: &str) -> Result<(), WordError> {
    let value = serde_json::from_value(serde_json::json!({ "rgb": rgb }))
        .map_err(|error| WordError(error.to_string()))?;
    run.formatting.get_or_insert_with(Default::default).color = Some(value);
    Ok(())
}

fn revision_id_matches(value: f64, id: &str) -> bool {
    review::comment_id_string(value) == id
}

fn resolve_run_changes(run: &mut betteroffice_docx::Run, revision_id: &str, accept: bool) -> bool {
    let Some(changes) = run.property_changes.take() else {
        return false;
    };
    let mut kept = Vec::new();
    let mut changed = false;
    for change in changes {
        if revision_id_matches(change.info.id, revision_id) {
            changed = true;
            if !accept {
                run.formatting = change.previous_formatting.clone();
            }
        } else {
            kept.push(change);
        }
    }
    run.property_changes = (!kept.is_empty()).then_some(kept);
    changed
}

fn resolve_inline_revision(
    nodes: &mut Vec<betteroffice_docx::InlineNode>,
    revision_id: &str,
    accept: bool,
) -> Result<bool, WordError> {
    let mut output = Vec::with_capacity(nodes.len());
    let mut changed = false;
    for node in nodes.drain(..) {
        match node {
            betteroffice_docx::InlineNode::Run(mut run) => {
                changed |= resolve_run_changes(&mut run, revision_id, accept);
                output.push(betteroffice_docx::InlineNode::Run(run));
            }
            betteroffice_docx::InlineNode::Hyperlink(mut link) => {
                changed |= resolve_inline_revision(&mut link.children, revision_id, accept)?;
                output.push(betteroffice_docx::InlineNode::Hyperlink(link));
            }
            betteroffice_docx::InlineNode::Tracked(tracked) => {
                if revision_id_matches(tracked.info.id, revision_id) {
                    changed = true;
                    let keep = match tracked.node_type.as_str() {
                        "insertion" | "moveTo" => accept,
                        "deletion" | "moveFrom" => !accept,
                        _ => false,
                    };
                    if keep {
                        output.extend(tracked.content);
                    }
                } else {
                    output.push(betteroffice_docx::InlineNode::Tracked(tracked));
                }
            }
            other => output.push(other),
        }
    }
    *nodes = output;
    Ok(changed)
}

fn resolve_paragraph_revision(
    paragraph: &mut betteroffice_docx::Paragraph,
    revision_id: &str,
    accept: bool,
) -> Result<bool, WordError> {
    let mut changed = false;
    if let Some(changes) = paragraph.property_changes.take() {
        let mut kept = Vec::new();
        for change in changes {
            if revision_id_matches(change.info.id, revision_id) {
                changed = true;
                if !accept {
                    paragraph.formatting = change.previous_formatting.clone();
                }
            } else {
                kept.push(change);
            }
        }
        paragraph.property_changes = (!kept.is_empty()).then_some(kept);
    }
    if paragraph
        .p_pr_ins
        .as_ref()
        .is_some_and(|info| revision_id_matches(info.id, revision_id))
    {
        paragraph.p_pr_ins = None;
        changed = true;
    }
    if paragraph
        .p_pr_del
        .as_ref()
        .is_some_and(|info| revision_id_matches(info.id, revision_id))
    {
        paragraph.p_pr_del = None;
        changed = true;
    }
    let mut output = Vec::with_capacity(paragraph.content.len());
    for content in paragraph.content.drain(..) {
        match content {
            betteroffice_docx::ParagraphContent::Tracked(tracked) => {
                if revision_id_matches(tracked.info.id, revision_id) {
                    changed = true;
                    let keep = match tracked.node_type.as_str() {
                        "insertion" | "moveTo" => accept,
                        "deletion" | "moveFrom" => !accept,
                        _ => false,
                    };
                    if keep {
                        for child in tracked.content {
                            output.push(betteroffice_docx::ParagraphContent::Inline(child));
                        }
                    }
                } else {
                    output.push(betteroffice_docx::ParagraphContent::Tracked(tracked));
                }
            }
            betteroffice_docx::ParagraphContent::Inline(
                betteroffice_docx::InlineNode::Hyperlink(mut link),
            ) => {
                changed |= resolve_inline_revision(&mut link.children, revision_id, accept)?;
                output.push(betteroffice_docx::ParagraphContent::Inline(
                    betteroffice_docx::InlineNode::Hyperlink(link),
                ));
            }
            betteroffice_docx::ParagraphContent::Inline(
                betteroffice_docx::InlineNode::Tracked(tracked),
            ) => {
                if revision_id_matches(tracked.info.id, revision_id) {
                    changed = true;
                    let keep = match tracked.node_type.as_str() {
                        "insertion" | "moveTo" => accept,
                        "deletion" | "moveFrom" => !accept,
                        _ => false,
                    };
                    if keep {
                        for child in tracked.content {
                            output.push(betteroffice_docx::ParagraphContent::Inline(child));
                        }
                    }
                } else {
                    output.push(betteroffice_docx::ParagraphContent::Inline(
                        betteroffice_docx::InlineNode::Tracked(tracked),
                    ));
                }
            }
            betteroffice_docx::ParagraphContent::Inline(betteroffice_docx::InlineNode::Run(
                mut run,
            )) => {
                changed |= resolve_run_changes(&mut run, revision_id, accept);
                output.push(betteroffice_docx::ParagraphContent::Inline(
                    betteroffice_docx::InlineNode::Run(run),
                ));
            }
            other => output.push(other),
        }
    }
    paragraph.content = output;
    Ok(changed)
}

fn resolve_revision_in_blocks(
    blocks: &mut [betteroffice_docx::BlockContent],
    revision_id: &str,
    accept: bool,
) -> Result<bool, WordError> {
    let mut changed = false;
    for block in blocks {
        match block {
            betteroffice_docx::BlockContent::Paragraph(paragraph) => {
                let paragraph = std::sync::Arc::make_mut(paragraph);
                changed |= resolve_paragraph_revision(paragraph, revision_id, accept)?;
            }
            betteroffice_docx::BlockContent::Table(table) => {
                let table = std::sync::Arc::make_mut(table);
                for row in &mut table.rows {
                    for cell in &mut row.cells {
                        changed |=
                            resolve_revision_in_blocks(&mut cell.content, revision_id, accept)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(changed)
}

fn locate_table_cell(
    blocks: &[betteroffice_docx::BlockContent],
    target: &betteroffice_docx::Paragraph,
    counter: &mut usize,
) -> Option<(usize, usize, usize)> {
    for block in blocks {
        let betteroffice_docx::BlockContent::Table(table) = block else {
            continue;
        };
        let table_index = *counter;
        *counter += 1;
        for (row_index, row) in table.rows.iter().enumerate() {
            for (col_index, cell) in row.cells.iter().enumerate() {
                if cell.content.iter().any(|block| {
                    matches!(block, betteroffice_docx::BlockContent::Paragraph(paragraph)
                        if std::ptr::eq(paragraph.as_ref(), target))
                }) {
                    return Some((table_index, row_index, col_index));
                }
                if let Some(found) = locate_table_cell(&cell.content, target, counter) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn cell_grid_span(cell: &betteroffice_docx::TableCell) -> usize {
    cell.formatting
        .as_ref()
        .and_then(|formatting| formatting.grid_span)
        .map(|span| span.round().max(1.0) as usize)
        .unwrap_or(1)
}

fn row_grid_columns(row: &betteroffice_docx::TableRow) -> usize {
    row.cells.iter().map(cell_grid_span).sum()
}

fn cell_has_text(cell: &betteroffice_docx::TableCell) -> bool {
    cell.content.iter().any(|block| match block {
        betteroffice_docx::BlockContent::Paragraph(paragraph) => {
            !betteroffice_docx::get_paragraph_text(paragraph)
                .trim()
                .is_empty()
        }
        _ => true,
    })
}

fn remove_table(
    blocks: &mut Vec<betteroffice_docx::BlockContent>,
    target: usize,
    counter: &mut usize,
) -> bool {
    let mut index = 0usize;
    while index < blocks.len() {
        let betteroffice_docx::BlockContent::Table(table) = &mut blocks[index] else {
            index += 1;
            continue;
        };
        let current = *counter;
        *counter += 1;
        if current == target {
            blocks.remove(index);
            return true;
        }
        let table = std::sync::Arc::make_mut(table);
        let mut found = false;
        for row in &mut table.rows {
            for cell in &mut row.cells {
                if remove_table(&mut cell.content, target, counter) {
                    found = true;
                    break;
                }
            }
            if found {
                break;
            }
        }
        if found {
            return true;
        }
        index += 1;
    }
    false
}

fn font_family_value(family: &str) -> docx_parse::FontFamily {
    docx_parse::FontFamily {
        ascii: Some(family.to_owned()),
        h_ansi: Some(family.to_owned()),
        east_asia: Some(family.to_owned()),
        cs: Some(family.to_owned()),
        ..Default::default()
    }
}

fn baseline_value(baseline: WordBaseline) -> Option<&'static str> {
    match baseline {
        WordBaseline::Normal => None,
        WordBaseline::Superscript => Some("superscript"),
        WordBaseline::Subscript => Some("subscript"),
    }
}

fn paragraph_shading(rgb: String) -> docx_parse::ShadingProperties {
    docx_parse::ShadingProperties {
        color: Some(docx_parse::ColorValue {
            auto: Some(true),
            ..Default::default()
        }),
        fill: Some(docx_parse::ColorValue {
            rgb: Some(rgb),
            ..Default::default()
        }),
        pattern: Some("clear".to_owned()),
    }
}

fn paragraph_border() -> docx_parse::BorderSpec {
    docx_parse::BorderSpec {
        style: "single".to_owned(),
        color: Some(docx_parse::ColorValue {
            rgb: Some("808080".to_owned()),
            ..Default::default()
        }),
        size: Some(6.0),
        space: Some(1.0),
        shadow: None,
        frame: None,
    }
}

fn paragraph_runs(paragraph: &betteroffice_docx::Paragraph) -> Vec<&betteroffice_docx::Run> {
    paragraph
        .content
        .iter()
        .filter_map(|content| match content {
            betteroffice_docx::ParagraphContent::Inline(betteroffice_docx::InlineNode::Run(
                run,
            )) => Some(run),
            _ => None,
        })
        .collect()
}

fn paragraph_runs_mut(
    paragraph: &mut betteroffice_docx::Paragraph,
) -> Vec<&mut betteroffice_docx::Run> {
    paragraph
        .content
        .iter_mut()
        .filter_map(|content| match content {
            betteroffice_docx::ParagraphContent::Inline(betteroffice_docx::InlineNode::Run(
                run,
            )) => Some(run),
            _ => None,
        })
        .collect()
}

fn comment_body_paragraph(text: &str) -> Result<betteroffice_docx::Paragraph, WordError> {
    serde_json::from_value(serde_json::json!({
        "type": "paragraph",
        "content": [{
            "type": "run",
            "content": [{ "type": "text", "text": text }]
        }]
    }))
    .map_err(|error| WordError(error.to_string()))
}

fn text_run_json(text: &str) -> serde_json::Value {
    serde_json::json!({
        "type": "run",
        "content": [{ "type": "text", "text": text }]
    })
}

fn page_field_json(field_type: &str, fallback: &str) -> serde_json::Value {
    serde_json::json!({
        "type": "simpleField",
        "instruction": format!(" {field_type} "),
        "fieldType": field_type,
        "content": [{
            "type": "run",
            "content": [{ "type": "text", "text": fallback }]
        }]
    })
}

fn build_page_number_footer(
    style: WordPageNumber,
) -> Result<Vec<betteroffice_docx::BlockContent>, WordError> {
    let page = page_field_json("PAGE", "1");
    let total = page_field_json("NUMPAGES", "1");
    let content = match style {
        WordPageNumber::Number => vec![page],
        WordPageNumber::PageOf => vec![page, text_run_json(" / "), total],
        WordPageNumber::ChinesePageOf => vec![
            text_run_json("第 "),
            page,
            text_run_json(" 页 / 共 "),
            total,
            text_run_json(" 页"),
        ],
    };
    let paragraph: betteroffice_docx::Paragraph = serde_json::from_value(serde_json::json!({
        "type": "paragraph",
        "formatting": { "alignment": "center" },
        "content": content
    }))
    .map_err(|error| WordError(error.to_string()))?;
    Ok(vec![betteroffice_docx::BlockContent::Paragraph(
        std::sync::Arc::new(paragraph),
    )])
}

fn paragraph_has_field(paragraph: &betteroffice_docx::Paragraph, field_type: &str) -> bool {
    paragraph.content.iter().any(|content| {
        let betteroffice_docx::ParagraphContent::Inline(node) = content else {
            return false;
        };
        let matches = |kind: &str, instruction: &str| {
            kind.eq_ignore_ascii_case(field_type)
                || instruction
                    .split_whitespace()
                    .any(|token| token.eq_ignore_ascii_case(field_type))
        };
        match node {
            betteroffice_docx::InlineNode::SimpleField(field) => {
                matches(&field.field_type, &field.instruction)
            }
            betteroffice_docx::InlineNode::ComplexField(field) => {
                matches(&field.field_type, &field.instruction)
            }
            _ => false,
        }
    })
}

fn build_paragraphs(text: &str) -> Result<Vec<betteroffice_docx::BlockContent>, WordError> {
    let lines: Vec<&str> = if text.is_empty() {
        vec![""]
    } else {
        text.split('\n').collect()
    };
    let mut blocks = Vec::with_capacity(lines.len());
    for line in lines {
        let paragraph: betteroffice_docx::Paragraph = serde_json::from_value(serde_json::json!({
            "type": "paragraph",
            "content": [{
                "type": "run",
                "content": [{ "type": "text", "text": line }]
            }]
        }))
        .map_err(|error| WordError(error.to_string()))?;
        blocks.push(betteroffice_docx::BlockContent::Paragraph(
            std::sync::Arc::new(paragraph),
        ));
    }
    Ok(blocks)
}

fn header_footer_text_of_kind(
    entries: &[(String, betteroffice_docx::HeaderFooter)],
    kind: &str,
    reference_id: Option<&str>,
) -> Option<String> {
    let (_, story) = reference_id
        .and_then(|id| entries.iter().find(|(entry_id, _)| entry_id == id))
        .or_else(|| entries.iter().find(|(_, story)| story.hdr_ftr_type == kind))
        .or_else(|| (kind == "default").then(|| entries.first()).flatten())?;
    let text = story
        .content
        .iter()
        .filter_map(|block| match block {
            betteroffice_docx::BlockContent::Paragraph(paragraph) => {
                Some(betteroffice_docx::get_paragraph_text(paragraph))
            }
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");
    Some(text)
}

fn encode_base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied();
        let third = chunk.get(2).copied();
        output.push(TABLE[usize::from(first >> 2)] as char);
        let index = (usize::from(first & 0x03) << 4) | usize::from(second.unwrap_or(0) >> 4);
        output.push(TABLE[index] as char);
        if let Some(second) = second {
            let index = (usize::from(second & 0x0f) << 2) | usize::from(third.unwrap_or(0) >> 6);
            output.push(TABLE[index] as char);
        } else {
            output.push('=');
        }
        if let Some(third) = third {
            output.push(TABLE[usize::from(third & 0x3f)] as char);
        } else {
            output.push('=');
        }
    }
    output
}

fn parse_word_hex(hex: &str) -> Result<String, WordError> {
    let value = hex.trim().trim_start_matches('#');
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(WordError("颜色需为 #RRGGBB 格式".to_owned()));
    }
    Ok(value.to_ascii_uppercase())
}

fn find_table<'a>(
    blocks: &'a [betteroffice_docx::BlockContent],
    target: usize,
    counter: &mut usize,
) -> Option<&'a betteroffice_docx::Table> {
    for block in blocks {
        let betteroffice_docx::BlockContent::Table(table) = block else {
            continue;
        };
        let table_index = *counter;
        *counter += 1;
        if table_index == target {
            return Some(table);
        }
        for row in &table.rows {
            for cell in &row.cells {
                if let Some(found) = find_table(&cell.content, target, counter) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn find_table_mut<'a>(
    blocks: &'a mut [betteroffice_docx::BlockContent],
    target: usize,
    counter: &mut usize,
) -> Option<&'a mut betteroffice_docx::Table> {
    for block in blocks {
        let betteroffice_docx::BlockContent::Table(table) = block else {
            continue;
        };
        let table_index = *counter;
        *counter += 1;
        let table = std::sync::Arc::make_mut(table);
        if table_index == target {
            return Some(table);
        }
        for row in &mut table.rows {
            for cell in &mut row.cells {
                if let Some(found) = find_table_mut(&mut cell.content, target, counter) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn color_hex(color: egui::Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

fn runs_text(runs: &[WordRun]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

fn replace_text_case_insensitive(
    text: &str,
    query: &str,
    replacement: &str,
    all: bool,
) -> (String, usize) {
    let needle: Vec<char> = query.chars().collect();
    if needle.is_empty() {
        return (text.to_owned(), 0);
    }
    let haystack: Vec<char> = text.chars().collect();
    let mut output = String::new();
    let mut index = 0usize;
    let mut count = 0usize;
    while index < haystack.len() {
        let matches = index + needle.len() <= haystack.len()
            && (0..needle.len()).all(|offset| {
                haystack[index + offset]
                    .to_lowercase()
                    .eq(needle[offset].to_lowercase())
            });
        if matches && (all || count == 0) {
            output.push_str(replacement);
            index += needle.len();
            count += 1;
        } else {
            output.push(haystack[index]);
            index += 1;
        }
    }
    (output, count)
}

/// Built-in paragraph list style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordListKind {
    Bullet,
    Numbered,
}

/// Page number styles for a Word footer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordPageNumber {
    /// Just the current page number.
    Number,
    /// Current page and total pages: `1 / 3`.
    PageOf,
    /// Chinese page label: `第 1 页 / 共 3 页`.
    ChinesePageOf,
}

/// Page border presets for a Word section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordPageBorder {
    Thin,
    Thick,
    None,
}

/// Horizontal alignment of a Word table between the page margins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordTableAlignment {
    Left,
    Center,
    Right,
}

/// Width algorithm of a Word table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordTableLayout {
    Autofit,
    Fixed,
}

/// Border presets for one Word table cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordCellBorder {
    All,
    Bottom,
    None,
}

/// Border presets for a Word table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordTableBorders {
    All,
    Outer,
    None,
}

/// Vertical alignment inside a table cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordCellVerticalAlign {
    Top,
    Center,
    Bottom,
}

/// Height rule for a Word table row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordRowHeightRule {
    AtLeast,
    Exact,
}

/// Text direction inside a Word table cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordCellTextDirection {
    Horizontal,
    Clockwise,
    CounterClockwise,
}

/// Host-provided image bytes and MIME type for Word image insertion.
pub type WordImageSource = (Vec<u8>, String);

type ImagePicker = Box<dyn Fn() -> Option<WordImageSource>>;

/// Numbering format for page numbers in a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordPageNumberFormat {
    Decimal,
    LowerRoman,
    UpperRoman,
    LowerLetter,
    UpperLetter,
}

impl WordPageNumberFormat {
    fn as_str(self) -> &'static str {
        match self {
            Self::Decimal => "decimal",
            Self::LowerRoman => "lowerRoman",
            Self::UpperRoman => "upperRoman",
            Self::LowerLetter => "lowerLetter",
            Self::UpperLetter => "upperLetter",
        }
    }

    fn from_str(value: Option<&str>) -> Self {
        match value {
            Some("lowerRoman") => Self::LowerRoman,
            Some("upperRoman") => Self::UpperRoman,
            Some("lowerLetter") => Self::LowerLetter,
            Some("upperLetter") => Self::UpperLetter,
            _ => Self::Decimal,
        }
    }
}

/// Vertical alignment of body text on a Word page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordSectionVerticalAlignment {
    Top,
    Center,
    Bottom,
    Both,
}

/// Common paper sizes, in portrait twips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordPaperSize {
    A3,
    A4,
    A5,
    Letter,
    Legal,
}

impl WordPaperSize {
    pub fn dimensions(self) -> (f64, f64) {
        match self {
            Self::A3 => (16_838.0, 23_811.0),
            Self::A4 => (11_906.0, 16_838.0),
            Self::A5 => (8_391.0, 11_906.0),
            Self::Letter => (12_240.0, 15_840.0),
            Self::Legal => (12_240.0, 20_160.0),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::A3 => "A3",
            Self::A4 => "A4",
            Self::A5 => "A5",
            Self::Letter => "Letter",
            Self::Legal => "Legal",
        }
    }
}

/// Page setup read from the final section, with margins in twips.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WordPageSetup {
    pub landscape: bool,
    pub margin_top: f64,
    pub margin_bottom: f64,
    pub margin_left: f64,
    pub margin_right: f64,
}

/// A paragraph as the edit API indexes it: `index` is what
/// `set_paragraph_text`, `format_paragraph` and friends take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordParagraphInfo {
    pub index: usize,
    pub text: String,
    pub style: Option<String>,
    pub level: Option<u8>,
}

/// A laid-out document: the engine's display list plus the text view of the body.
pub struct WordDocument {
    blocks: Vec<WordBlock>,
    title: String,
    tables: usize,
    engine: WordEngine,
    text: Document,
    source: Vec<u8>,
    review: WordReview,
    review_loaded: bool,
    undo_stack: Vec<Vec<u8>>,
    redo_stack: Vec<Vec<u8>>,
}

const WORD_HISTORY_LIMIT: usize = 64;

impl WordDocument {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, WordError> {
        let engine = WordEngine::open(&bytes).map_err(WordError)?;
        let text = Document::open(&bytes).map_err(|error| WordError(error.to_string()))?;
        let blocks = build_blocks(&text);
        let title = blocks
            .iter()
            .find_map(|block| match block {
                WordBlock::Heading { level: 0, runs } => Some(runs_text(runs).trim().to_owned()),
                _ => None,
            })
            .or_else(|| {
                blocks
                    .iter()
                    .map(WordBlock::plain_text)
                    .find(|text| !text.trim().is_empty())
            })
            .unwrap_or_else(|| "Word".to_owned());
        let tables = text.structure().body_tables;
        Ok(Self {
            blocks,
            title,
            tables,
            engine,
            text,
            source: bytes,
            review: WordReview::default(),
            review_loaded: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    /// The bytes this document was opened from, edited content included.
    pub fn source(&self) -> &[u8] {
        &self.source
    }

    /// The edited document as the engine saves it.
    pub fn save_bytes(&self) -> Result<Vec<u8>, WordError> {
        Ok(self.source.clone())
    }

    /// A page's size in CSS pixels.
    pub fn page_size(&self, page: usize) -> (f32, f32) {
        self.engine
            .pages()
            .get(page)
            .map(|size| (size.width, size.height))
            .unwrap_or((816.0, 1056.0))
    }

    /// The index in `paragraphs()` of the paragraph under a point on a page,
    /// in CSS pixels.
    pub fn paragraph_at(&self, page: usize, x: f32, y: f32) -> Option<usize> {
        let key = self.engine.paragraph_key_at(page, x, y)?;
        let ordinal = key.strip_prefix("body:p")?.parse::<usize>().ok()?;
        let paragraph = self
            .text
            .body()
            .content
            .iter()
            .filter_map(|block| match block {
                betteroffice_docx::BlockContent::Paragraph(paragraph) => Some(paragraph.as_ref()),
                _ => None,
            })
            .nth(ordinal)?;
        self.text
            .paragraphs()
            .iter()
            .position(|candidate| std::ptr::eq(*candidate, paragraph))
    }

    /// A paragraph's text as the text model holds it.
    pub fn paragraph_text(&self, index: usize) -> Option<String> {
        self.text
            .paragraphs()
            .get(index)
            .map(|paragraph| betteroffice_docx::get_paragraph_text(paragraph))
    }

    /// Every paragraph the edit API can address, in index order, with the
    /// style and heading level the model carries.
    pub fn paragraph_entries(&self) -> Vec<WordParagraphInfo> {
        self.text
            .paragraphs()
            .into_iter()
            .enumerate()
            .map(|(index, paragraph)| WordParagraphInfo {
                index,
                text: betteroffice_docx::get_paragraph_text(paragraph),
                style: paragraph
                    .formatting
                    .as_ref()
                    .and_then(|formatting| formatting.style_id.clone()),
                level: paragraph_level(paragraph),
            })
            .collect()
    }

    /// Non-empty heading paragraphs in document order, with their level.
    pub fn headings(&self) -> Vec<WordParagraphInfo> {
        self.paragraph_entries()
            .into_iter()
            .filter(|entry| entry.level.is_some() && !entry.text.trim().is_empty())
            .collect()
    }

    /// Paragraph indexes whose plain text contains `query` (case-insensitive).
    pub fn search_paragraphs(&self, query: &str) -> Vec<usize> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        self.text
            .paragraphs()
            .iter()
            .enumerate()
            .filter_map(|(index, paragraph)| {
                let text = betteroffice_docx::get_paragraph_text(paragraph).to_lowercase();
                text.contains(&needle).then_some(index)
            })
            .collect()
    }

    /// Replace occurrences of `query` in one paragraph, case-insensitively.
    /// Returns how many occurrences changed.
    pub fn replace_in_paragraph(
        &mut self,
        index: usize,
        query: &str,
        replacement: &str,
        all: bool,
    ) -> Result<usize, WordError> {
        if query.trim().is_empty() {
            return Err(WordError("查找内容不能为空".to_owned()));
        }
        let Some(text) = self.paragraph_text(index) else {
            return Err(WordError("段落不存在".to_owned()));
        };
        let (updated, count) = replace_text_case_insensitive(&text, query, replacement, all);
        if count == 0 {
            return Ok(0);
        }
        self.set_paragraph_text(index, &updated)?;
        Ok(count)
    }

    /// Replace every occurrence of `query` across the document body in one
    /// save / relayout pass. Returns how many occurrences changed.
    pub fn replace_all(&mut self, query: &str, replacement: &str) -> Result<usize, WordError> {
        if query.trim().is_empty() {
            return Err(WordError("查找内容不能为空".to_owned()));
        }
        let indices = self.search_paragraphs(query);
        if indices.is_empty() {
            return Ok(0);
        }
        let mut total = 0usize;
        for index in indices {
            let Some(text) = self.paragraph_text(index) else {
                continue;
            };
            let (updated, count) = replace_text_case_insensitive(&text, query, replacement, true);
            if count == 0 {
                continue;
            }
            self.text
                .replace_paragraph_text_at(index, &updated)
                .map_err(|error| WordError(error.to_string()))?;
            total += count;
        }
        if total > 0 {
            let bytes = self
                .text
                .save()
                .map_err(|error| WordError(error.to_string()))?;
            self.reload(bytes)?;
        }
        Ok(total)
    }

    /// First laid-out page containing a paragraph, when the paragraph is a
    /// top-level body paragraph represented in the display list.
    pub fn page_of_paragraph(&self, index: usize) -> Option<usize> {
        let paragraphs = self.text.paragraphs();
        let paragraph = *paragraphs.get(index)?;
        let ordinal = self
            .text
            .body()
            .content
            .iter()
            .filter_map(|block| match block {
                betteroffice_docx::BlockContent::Paragraph(paragraph) => Some(paragraph.as_ref()),
                _ => None,
            })
            .position(|candidate| std::ptr::eq(candidate, paragraph))?;
        self.engine
            .page_of_paragraph_key(&format!("body:p{ordinal}"))
    }

    /// Bold, italic and alignment for one paragraph, written through the model.
    pub fn format_paragraph(
        &mut self,
        index: usize,
        bold: Option<bool>,
        italic: Option<bool>,
        alignment: Option<&'static str>,
    ) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            if let Some(alignment) = alignment {
                paragraph
                    .formatting
                    .get_or_insert_with(Default::default)
                    .alignment = Some(alignment.to_owned());
            }
            for content in &mut paragraph.content {
                if let betteroffice_docx::ParagraphContent::Inline(node) = content {
                    let betteroffice_docx::InlineNode::Run(run) = node else {
                        continue;
                    };
                    let formatting = run.formatting.get_or_insert_with(Default::default);
                    if let Some(bold) = bold {
                        formatting.bold = Some(bold);
                    }
                    if let Some(italic) = italic {
                        formatting.italic = Some(italic);
                    }
                }
            }
            Ok(())
        })
    }

    fn mutate_paragraph(
        &mut self,
        index: usize,
        mutate: impl FnOnce(&mut Paragraph) -> Result<(), WordError>,
    ) -> Result<(), WordError> {
        {
            let model = self.text.model_mut();
            let Some(paragraph) = paragraph_mut_at(&mut model.body.content, index) else {
                return Err(WordError("段落不存在".to_owned()));
            };
            mutate(paragraph)?;
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Paragraph alignment value ("left" / "center" / "right" / "both" / "distribute"), when set.
    pub fn paragraph_alignment(&self, index: usize) -> Option<String> {
        self.text
            .paragraphs()
            .get(index)
            .and_then(|paragraph| paragraph.formatting.as_ref())
            .and_then(|formatting| formatting.alignment.clone())
    }

    /// Whether a paragraph is laid out right-to-left.
    pub fn paragraph_bidi(&self, index: usize) -> bool {
        self.text
            .paragraphs()
            .get(index)
            .and_then(|paragraph| paragraph.formatting.as_ref())
            .and_then(|formatting| formatting.bidi)
            .unwrap_or(false)
    }

    /// Enable or clear right-to-left paragraph flow and run direction.
    pub fn set_paragraph_bidi(&mut self, index: usize, enabled: bool) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            formatting.bidi = if enabled { Some(true) } else { None };
            for run in paragraph_runs_mut(paragraph) {
                let formatting = run.formatting.get_or_insert_with(Default::default);
                formatting.rtl = if enabled { Some(true) } else { None };
            }
            Ok(())
        })
    }

    /// The font family of a paragraph's first run, when set.
    pub fn paragraph_font_family(&self, index: usize) -> Option<String> {
        let paragraph = *self.text.paragraphs().get(index)?;
        let family = paragraph_runs(paragraph)
            .into_iter()
            .find_map(|run| run.formatting.as_ref()?.font_family.as_ref())?;
        family
            .ascii
            .clone()
            .or_else(|| family.east_asia.clone())
            .or_else(|| family.h_ansi.clone())
            .or_else(|| family.cs.clone())
    }

    /// Set or clear the font family on every run of a paragraph.
    pub fn set_paragraph_font_family(
        &mut self,
        index: usize,
        family: Option<&str>,
    ) -> Result<(), WordError> {
        let family = family.map(str::trim).filter(|family| !family.is_empty());
        if family.is_some_and(|family| family.chars().count() > 64) {
            return Err(WordError("字体名称无效".to_owned()));
        }
        let family = family.map(str::to_owned);
        self.mutate_paragraph(index, move |paragraph| {
            for run in paragraph_runs_mut(paragraph) {
                let formatting = run.formatting.get_or_insert_with(Default::default);
                formatting.font_family = family.as_deref().map(font_family_value);
            }
            Ok(())
        })
    }

    /// Character spacing of a paragraph's first run in points.
    pub fn paragraph_character_spacing(&self, index: usize) -> Option<f64> {
        let paragraph = *self.text.paragraphs().get(index)?;
        let spacing = paragraph_runs(paragraph)
            .into_iter()
            .find_map(|run| run.formatting.as_ref()?.spacing)?;
        Some(spacing / 20.0)
    }

    /// Set or clear character spacing (points) on every run of a paragraph.
    pub fn set_paragraph_character_spacing(
        &mut self,
        index: usize,
        spacing_pt: Option<f64>,
    ) -> Result<(), WordError> {
        if let Some(spacing) = spacing_pt {
            if !spacing.is_finite() || !(-20.0..=100.0).contains(&spacing) {
                return Err(WordError("字符间距超出范围".to_owned()));
            }
        }
        self.mutate_paragraph(index, move |paragraph| {
            for run in paragraph_runs_mut(paragraph) {
                let formatting = run.formatting.get_or_insert_with(Default::default);
                formatting.spacing = spacing_pt.map(|spacing| (spacing * 20.0).round());
            }
            Ok(())
        })
    }

    /// Set every run's font size (points) in a paragraph.
    pub fn set_paragraph_font_size(&mut self, index: usize, size: f64) -> Result<(), WordError> {
        if !size.is_finite() || !(4.0..=96.0).contains(&size) {
            return Err(WordError("字号超出范围".to_owned()));
        }
        self.mutate_paragraph(index, move |paragraph| {
            for_each_run(paragraph, |run| {
                run.formatting
                    .get_or_insert_with(Default::default)
                    .font_size = Some(size);
            });
            Ok(())
        })
    }

    /// Toggle underline on every run in a paragraph.
    pub fn set_paragraph_underline(
        &mut self,
        index: usize,
        enabled: bool,
    ) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            let mut error = None;
            for_each_run(paragraph, |run| {
                let value = serde_json::from_value(serde_json::json!({
                    "style": if enabled { "single" } else { "none" }
                }));
                match value {
                    Ok(value) => {
                        run.formatting
                            .get_or_insert_with(Default::default)
                            .underline = Some(value);
                    }
                    Err(err) => error = Some(WordError(err.to_string())),
                }
            });
            error.map_or(Ok(()), Err)
        })
    }

    /// Toggle strikethrough on every run in a paragraph.
    pub fn set_paragraph_strike(&mut self, index: usize, enabled: bool) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            for_each_run(paragraph, |run| {
                run.formatting.get_or_insert_with(Default::default).strike = Some(enabled);
            });
            Ok(())
        })
    }

    /// Set every run's text colour to a `#rrggbb` hex value.
    pub fn set_paragraph_color(&mut self, index: usize, hex: &str) -> Result<(), WordError> {
        let rgb = hex.trim().trim_start_matches('#').to_ascii_uppercase();
        if rgb.len() != 6 || !rgb.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return Err(WordError("颜色格式无效".to_owned()));
        }
        self.mutate_paragraph(index, move |paragraph| {
            let mut error = None;
            for_each_run(paragraph, |run| {
                let value = serde_json::from_value(serde_json::json!({ "rgb": rgb }));
                match value {
                    Ok(value) => {
                        run.formatting.get_or_insert_with(Default::default).color = Some(value);
                    }
                    Err(err) => error = Some(WordError(err.to_string())),
                }
            });
            error.map_or(Ok(()), Err)
        })
    }

    /// Set paragraph spacing before / after, in points.
    pub fn set_paragraph_spacing(
        &mut self,
        index: usize,
        before_pt: f64,
        after_pt: f64,
    ) -> Result<(), WordError> {
        if !before_pt.is_finite()
            || !after_pt.is_finite()
            || !(0.0..=300.0).contains(&before_pt)
            || !(0.0..=300.0).contains(&after_pt)
        {
            return Err(WordError("段间距超出范围".to_owned()));
        }
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            formatting.space_before = Some((before_pt * 20.0).round());
            formatting.space_after = Some((after_pt * 20.0).round());
            formatting.before_autospacing = Some(false);
            formatting.after_autospacing = Some(false);
            Ok(())
        })
    }

    /// Set a paragraph's line spacing as a multiple (1.0 = single).
    pub fn set_paragraph_line_spacing(
        &mut self,
        index: usize,
        multiplier: f64,
    ) -> Result<(), WordError> {
        if !multiplier.is_finite() || !(0.5..=5.0).contains(&multiplier) {
            return Err(WordError("行距超出范围".to_owned()));
        }
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            formatting.line_spacing = Some((240.0 * multiplier).round());
            formatting.line_spacing_rule = Some("auto".to_owned());
            Ok(())
        })
    }

    /// Current built-in list style on a paragraph, if any.
    pub fn paragraph_list_kind(&self, index: usize) -> Option<WordListKind> {
        let paragraph = self.text.paragraphs().get(index).copied()?;
        let props = paragraph.formatting.as_ref()?.num_pr.as_ref()?;
        let num_id = props.num_id?;
        let numbering = &self.text.model().numbering;
        let instance = numbering
            .nums
            .iter()
            .find(|item| (item.num_id - num_id).abs() < 0.5)?;
        let abstract_num = numbering
            .abstract_nums
            .iter()
            .find(|item| (item.abstract_num_id - instance.abstract_num_id).abs() < 0.5)?;
        let format = abstract_num
            .levels
            .first()
            .map(|level| level.num_fmt.as_str())?;
        if format == "bullet" {
            Some(WordListKind::Bullet)
        } else if format == "decimal" {
            Some(WordListKind::Numbered)
        } else {
            None
        }
    }

    fn ensure_list_definition(
        model: &mut betteroffice_docx::DocumentModel,
        kind: WordListKind,
    ) -> f64 {
        let (name, num_fmt, lvl_text) = match kind {
            WordListKind::Bullet => ("Danmo Bullet", "bullet", "•"),
            WordListKind::Numbered => ("Danmo Number", "decimal", "%1."),
        };
        if let Some(abstract_num) = model.numbering.abstract_nums.iter().find(|item| {
            item.levels
                .first()
                .is_some_and(|level| level.num_fmt == num_fmt && level.lvl_text == lvl_text)
        }) {
            let abstract_id = abstract_num.abstract_num_id;
            if let Some(instance) = model
                .numbering
                .nums
                .iter()
                .find(|item| (item.abstract_num_id - abstract_id).abs() < 0.5)
            {
                return instance.num_id;
            }
            let next_num = model
                .numbering
                .nums
                .iter()
                .map(|item| item.num_id)
                .fold(0.0_f64, f64::max)
                .floor()
                + 1.0;
            model.numbering.nums.push(docx_parse::NumberingInstance {
                num_id: next_num,
                abstract_num_id: abstract_id,
                level_overrides: None,
            });
            return next_num;
        }
        let next_abstract = model
            .numbering
            .abstract_nums
            .iter()
            .map(|item| item.abstract_num_id)
            .fold(0.0_f64, f64::max)
            .floor()
            + 1.0;
        let next_num = model
            .numbering
            .nums
            .iter()
            .map(|item| item.num_id)
            .fold(0.0_f64, f64::max)
            .floor()
            + 1.0;
        let bullet_marks = ["•", "◦", "▪"];
        let levels: Vec<docx_parse::ListLevel> = (0..9usize)
            .map(|level_index| {
                let text = match kind {
                    WordListKind::Bullet => {
                        bullet_marks[level_index % bullet_marks.len()].to_owned()
                    }
                    WordListKind::Numbered => format!("%{}.", level_index + 1),
                };
                docx_parse::ListLevel {
                    ilvl: level_index as f64,
                    start: Some(1.0),
                    num_fmt: num_fmt.to_owned(),
                    lvl_text: if level_index == 0 {
                        lvl_text.to_owned()
                    } else {
                        text
                    },
                    lvl_jc: None,
                    suffix: None,
                    p_pr: (level_index > 0).then(|| docx_parse::ParagraphFormatting {
                        indent_left: Some(720.0 * (level_index as f64 + 1.0)),
                        indent_first_line: Some(-360.0),
                        hanging_indent: Some(true),
                        ..Default::default()
                    }),
                    r_pr: None,
                    lvl_restart: None,
                    is_lgl: None,
                    legacy: None,
                }
            })
            .collect();
        model
            .numbering
            .abstract_nums
            .push(docx_parse::AbstractNumbering {
                abstract_num_id: next_abstract,
                multi_level_type: Some("multilevel".to_owned()),
                num_style_link: None,
                style_link: None,
                levels,
                name: Some(name.to_owned()),
            });
        model.numbering.nums.push(docx_parse::NumberingInstance {
            num_id: next_num,
            abstract_num_id: next_abstract,
            level_overrides: None,
        });
        next_num
    }

    /// Current list nesting level (0–8) of a paragraph.
    pub fn paragraph_list_level(&self, index: usize) -> Option<u8> {
        let paragraph = self.text.paragraphs().get(index).copied()?;
        let ilvl = paragraph
            .formatting
            .as_ref()?
            .num_pr
            .as_ref()?
            .ilvl
            .unwrap_or(0.0);
        Some(ilvl.round().clamp(0.0, 8.0) as u8)
    }

    /// Set the list nesting level (0–8) of a paragraph that already has a list.
    pub fn set_paragraph_list_level(&mut self, index: usize, level: u8) -> Result<(), WordError> {
        if level > 8 {
            return Err(WordError("列表级别超出范围".to_owned()));
        }
        self.mutate_paragraph(index, move |paragraph| {
            let num_pr = paragraph
                .formatting
                .as_mut()
                .and_then(|formatting| formatting.num_pr.as_mut())
                .ok_or_else(|| WordError("段落没有列表".to_owned()))?;
            num_pr.ilvl = Some(level as f64);
            Ok(())
        })
    }

    /// Apply or clear a built-in bullet / numbered list style on a paragraph.
    pub fn set_paragraph_list(
        &mut self,
        index: usize,
        list: Option<WordListKind>,
    ) -> Result<(), WordError> {
        let num_id = list.map(|kind| Self::ensure_list_definition(self.text.model_mut(), kind));
        {
            let model = self.text.model_mut();
            let mut seen = 0usize;
            let mut found = None;
            for block in &mut model.body.content {
                let betteroffice_docx::BlockContent::Paragraph(paragraph) = block else {
                    continue;
                };
                if seen == index {
                    found = Some(paragraph);
                    break;
                }
                seen += 1;
            }
            let Some(paragraph) = found else {
                return Err(WordError("段落不存在".to_owned()));
            };
            let paragraph = std::sync::Arc::make_mut(paragraph);
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            let existing_level = formatting
                .num_pr
                .as_ref()
                .and_then(|properties| properties.ilvl)
                .unwrap_or(0.0)
                .clamp(0.0, 8.0);
            formatting.num_pr = num_id.map(|num_id| docx_parse::NumberingProperties {
                num_id: Some(num_id),
                ilvl: Some(existing_level),
            });
            formatting.num_pr_from_style = None;
        }
        let bytes = self.save_with_numbering()?;
        self.reload(bytes)
    }

    fn save_with_numbering(&mut self) -> Result<Vec<u8>, WordError> {
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        let xml = docx_parse::serializer::numbering::serialize_numbering_xml(
            &self.text.model().numbering,
        );
        let Ok(mut parts) = ooxml_opc::unzip_parts(&bytes) else {
            return Ok(bytes);
        };
        let Some(entry) = parts
            .iter_mut()
            .find(|(name, _)| name == "word/numbering.xml")
        else {
            return Ok(bytes);
        };
        entry.1 = xml.into_bytes();
        ooxml_opc::rezip_parts(&parts).map_err(WordError)
    }

    /// Set or clear the "page break before" property on a paragraph.
    pub fn set_paragraph_page_break_before(
        &mut self,
        index: usize,
        enabled: bool,
    ) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            formatting.page_break_before = if enabled { Some(true) } else { None };
            Ok(())
        })
    }

    /// Move a top-level body paragraph one block up or down in the document.
    pub fn move_paragraph(&mut self, index: usize, up: bool) -> Result<(), WordError> {
        let position = {
            let paragraphs = self.text.paragraphs();
            let target = *paragraphs
                .get(index)
                .ok_or_else(|| WordError("段落不存在".to_owned()))?;
            self.text
                .body()
                .content
                .iter()
                .position(|block| match block {
                    betteroffice_docx::BlockContent::Paragraph(paragraph) => {
                        std::ptr::eq(paragraph.as_ref(), target)
                    }
                    _ => false,
                })
                .ok_or_else(|| WordError("只能移动正文段落".to_owned()))?
        };
        let target = if up {
            if position == 0 {
                return Err(WordError("已经是第一个段落".to_owned()));
            }
            position - 1
        } else {
            if position + 1 >= self.text.body().content.len() {
                return Err(WordError("已经是最后一个段落".to_owned()));
            }
            position + 1
        };
        {
            let model = self.text.model_mut();
            model.body.content.swap(position, target);
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Change the left indent of a paragraph by delta_pt points (clamped at 0).
    pub fn adjust_paragraph_indent(
        &mut self,
        index: usize,
        delta_pt: f64,
    ) -> Result<(), WordError> {
        if !delta_pt.is_finite() || !(-200.0..=200.0).contains(&delta_pt) {
            return Err(WordError("缩进超出范围".to_owned()));
        }
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            let current = formatting.indent_left.unwrap_or(0.0);
            let next = (current + delta_pt * 20.0).max(0.0).round();
            formatting.indent_left = Some(next);
            formatting.indent_left_chars = None;
            Ok(())
        })
    }

    /// Footnotes or endnotes currently in the document in id order.
    pub fn notes(&self, kind: WordNoteKind) -> Vec<WordNote> {
        let model = self.text.model();
        let entries = match kind {
            WordNoteKind::Footnote => &model.footnotes,
            WordNoteKind::Endnote => &model.endnotes,
        };
        let mut notes: Vec<WordNote> = entries
            .iter()
            .filter(|note| !note.is_separator())
            .filter_map(|note| {
                let id = note.id.round();
                if !id.is_finite() || id < 0.0 {
                    return None;
                }
                let text = note
                    .content
                    .iter()
                    .filter_map(|block| match block {
                        betteroffice_docx::BlockContent::Paragraph(paragraph) => {
                            Some(betteroffice_docx::get_paragraph_text(paragraph))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                Some(WordNote {
                    id: id as u32,
                    kind,
                    text: text.trim_start().to_owned(),
                })
            })
            .collect();
        notes.sort_by_key(|note| note.id);
        notes
    }

    /// Attach a footnote to the end of a body paragraph.
    pub fn insert_footnote(&mut self, index: usize, text: &str) -> Result<u32, WordError> {
        self.insert_note(WordNoteKind::Footnote, index, text)
    }

    /// Attach an endnote to the end of a body paragraph.
    pub fn insert_endnote(&mut self, index: usize, text: &str) -> Result<u32, WordError> {
        self.insert_note(WordNoteKind::Endnote, index, text)
    }

    fn insert_note(
        &mut self,
        kind: WordNoteKind,
        index: usize,
        text: &str,
    ) -> Result<u32, WordError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(WordError("注释内容不能为空".to_owned()));
        }
        let id = {
            let model = self.text.model_mut();
            let max_id = match kind {
                WordNoteKind::Footnote => &model.footnotes,
                WordNoteKind::Endnote => &model.endnotes,
            }
            .iter()
            .map(|note| note.id.round() as i64)
            .max()
            .unwrap_or(0)
            .max(0);
            let id = (max_id + 1) as u32;
            let blocks = Self::build_note_blocks(kind, f64::from(id), text)?;
            let separators = match kind {
                WordNoteKind::Footnote => &mut model.footnote_separators,
                WordNoteKind::Endnote => &mut model.endnote_separators,
            };
            if separators.is_empty() {
                separators.extend(Self::build_note_separators(kind)?);
            }
            let entries = match kind {
                WordNoteKind::Footnote => &mut model.footnotes,
                WordNoteKind::Endnote => &mut model.endnotes,
            };
            entries.push(docx_parse::Note {
                story_type: kind.story_type().to_owned(),
                id: f64::from(id),
                note_type: "normal".to_owned(),
                content: blocks,
                custom_root_bindings: Vec::new(),
                verbatim_xml: None,
                source_ordinal: None,
            });
            let mut seen = 0usize;
            let mut found = None;
            for block in &mut model.body.content {
                let betteroffice_docx::BlockContent::Paragraph(paragraph) = block else {
                    continue;
                };
                if seen == index {
                    found = Some(paragraph);
                    break;
                }
                seen += 1;
            }
            let Some(paragraph) = found else {
                entries.pop();
                return Err(WordError("段落不存在".to_owned()));
            };
            let reference: betteroffice_docx::InlineNode =
                serde_json::from_value(serde_json::json!({
                    "type": "run",
                    "formatting": { "styleId": kind.reference_style() },
                    "content": [{ "type": kind.ref_type(), "id": f64::from(id) }]
                }))
                .map_err(|error| WordError(error.to_string()))?;
            std::sync::Arc::make_mut(paragraph)
                .content
                .push(docx_parse::ParagraphContent::Inline(reference));
            id
        };
        self.ensure_note_relationship(kind);
        self.save_and_reload()?;
        Ok(id)
    }

    fn build_note_separators(kind: WordNoteKind) -> Result<Vec<docx_parse::Note>, WordError> {
        let mut notes = Vec::with_capacity(2);
        for (id, note_type, marker) in [
            (-1.0, "separator", "separator"),
            (0.0, "continuationSeparator", "continuationSeparator"),
        ] {
            let paragraph: betteroffice_docx::Paragraph =
                serde_json::from_value(serde_json::json!({
                    "type": "paragraph",
                    "content": [{
                        "type": "run",
                        "content": [{ "type": marker }]
                    }]
                }))
                .map_err(|error| WordError(error.to_string()))?;
            notes.push(docx_parse::Note {
                story_type: kind.story_type().to_owned(),
                id,
                note_type: note_type.to_owned(),
                content: vec![betteroffice_docx::BlockContent::Paragraph(
                    std::sync::Arc::new(paragraph),
                )],
                custom_root_bindings: Vec::new(),
                verbatim_xml: None,
                source_ordinal: None,
            });
        }
        Ok(notes)
    }

    fn build_note_blocks(
        kind: WordNoteKind,
        id: f64,
        text: &str,
    ) -> Result<Vec<betteroffice_docx::BlockContent>, WordError> {
        let lines: Vec<&str> = if text.is_empty() {
            vec![""]
        } else {
            text.split('\n').collect()
        };
        let mut blocks = Vec::with_capacity(lines.len());
        for (position, line) in lines.iter().enumerate() {
            let content = if position == 0 {
                serde_json::json!([{
                    "type": "run",
                    "formatting": { "styleId": kind.reference_style() },
                    "content": [
                        { "type": kind.ref_mark_type() },
                        { "type": "text", "text": " " },
                        { "type": "text", "text": line, "preserveSpace": true }
                    ]
                }])
            } else {
                serde_json::json!([{
                    "type": "run",
                    "content": [{ "type": "text", "text": line, "preserveSpace": true }]
                }])
            };
            let paragraph: betteroffice_docx::Paragraph = serde_json::from_value(
                serde_json::json!({ "type": "paragraph", "content": content }),
            )
            .map_err(|error| WordError(error.to_string()))?;
            blocks.push(betteroffice_docx::BlockContent::Paragraph(
                std::sync::Arc::new(paragraph),
            ));
        }
        let _ = id;
        Ok(blocks)
    }

    fn ensure_note_relationship(&mut self, kind: WordNoteKind) {
        let model = self.text.model_mut();
        if model
            .relationships
            .iter()
            .any(|(_, relationship)| relationship.relationship_type == kind.relation_type())
        {
            return;
        }
        let mut ordinal = 1usize;
        let id = loop {
            let candidate = format!("rIdDanmo{}", kind.story_type());
            if !model.relationships.iter().any(|(existing, relationship)| {
                existing == &candidate || relationship.id == candidate
            }) {
                break candidate;
            }
            ordinal += 1;
            if ordinal > 1000 {
                break format!("rIdDanmo{}{}", kind.story_type(), ordinal);
            }
        };
        model.relationships.push((
            id.clone(),
            docx_parse::Relationship {
                id: id.clone(),
                relationship_type: kind.relation_type().to_owned(),
                target: kind.target().to_owned(),
                target_mode: None,
            },
        ));
    }

    /// Replace the text of a footnote or endnote by id.
    pub fn set_note_text(
        &mut self,
        kind: WordNoteKind,
        id: u32,
        text: &str,
    ) -> Result<(), WordError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(WordError("注释内容不能为空".to_owned()));
        }
        let blocks = Self::build_note_blocks(kind, f64::from(id), text)?;
        let mut changed = false;
        {
            let model = self.text.model_mut();
            let entries = match kind {
                WordNoteKind::Footnote => &mut model.footnotes,
                WordNoteKind::Endnote => &mut model.endnotes,
            };
            for note in entries {
                if !note.is_separator() && note.id.round() as u32 == id {
                    note.content = blocks.clone();
                    note.verbatim_xml = None;
                    note.source_ordinal = None;
                    changed = true;
                    break;
                }
            }
        }
        if !changed {
            return Err(WordError("注释不存在".to_owned()));
        }
        self.save_and_reload()
    }

    /// Delete a footnote or endnote and remove its references from body paragraphs.
    pub fn delete_note(&mut self, kind: WordNoteKind, id: u32) -> Result<(), WordError> {
        let changed;
        {
            let model = self.text.model_mut();
            let entries = match kind {
                WordNoteKind::Footnote => &mut model.footnotes,
                WordNoteKind::Endnote => &mut model.endnotes,
            };
            let before = entries.len();
            entries.retain(|note| note.is_separator() || note.id.round() as u32 != id);
            changed = entries.len() != before;
            if changed {
                fn strip(inline: &mut betteroffice_docx::InlineNode, kind: WordNoteKind, id: f64) {
                    match inline {
                        betteroffice_docx::InlineNode::Run(run) => {
                            run.content.retain(|content| match (kind, content) {
                                (
                                    WordNoteKind::Footnote,
                                    betteroffice_docx::RunContent::FootnoteRef { id: note, .. },
                                )
                                | (
                                    WordNoteKind::Endnote,
                                    betteroffice_docx::RunContent::EndnoteRef { id: note, .. },
                                ) => (note.round() - id).abs() > 1e-9,
                                _ => true,
                            });
                        }
                        betteroffice_docx::InlineNode::Tracked(tracked) => {
                            for child in &mut tracked.content {
                                strip(child, kind, id);
                            }
                        }
                        _ => {}
                    }
                }
                for block in &mut model.body.content {
                    if let betteroffice_docx::BlockContent::Paragraph(paragraph) = block {
                        let paragraph = std::sync::Arc::make_mut(paragraph);
                        for content in &mut paragraph.content {
                            match content {
                                docx_parse::ParagraphContent::Inline(inline) => {
                                    strip(inline, kind, f64::from(id));
                                }
                                docx_parse::ParagraphContent::Tracked(tracked) => {
                                    for inline in &mut tracked.content {
                                        strip(inline, kind, f64::from(id));
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        if !changed {
            return Err(WordError("注释不存在".to_owned()));
        }
        self.save_and_reload()
    }

    /// Custom tab stops of a paragraph in points.
    pub fn paragraph_tab_stops(&self, index: usize) -> Vec<WordTabStop> {
        self.text
            .paragraphs()
            .get(index)
            .copied()
            .and_then(|paragraph| paragraph.formatting.as_ref())
            .and_then(|formatting| formatting.tabs.as_deref())
            .unwrap_or_default()
            .iter()
            .filter_map(|stop| {
                let alignment = match stop.alignment.as_str() {
                    "center" => WordTabAlignment::Center,
                    "right" => WordTabAlignment::Right,
                    "decimal" => WordTabAlignment::Decimal,
                    "left" | "start" => WordTabAlignment::Left,
                    _ => return None,
                };
                let leader = match stop.leader.as_deref() {
                    Some("dot") | Some("middleDot") => WordTabLeader::Dot,
                    Some("hyphen") => WordTabLeader::Hyphen,
                    Some("underscore") => WordTabLeader::Underscore,
                    _ => WordTabLeader::None,
                };
                Some(WordTabStop {
                    position: stop.position / 20.0,
                    alignment,
                    leader,
                })
            })
            .collect()
    }

    /// Replace a paragraph's custom tab stops (positions in points, sorted).
    pub fn set_paragraph_tab_stops(
        &mut self,
        index: usize,
        stops: Vec<WordTabStop>,
    ) -> Result<(), WordError> {
        if stops.len() > 32 {
            return Err(WordError("制表位数量超出范围".to_owned()));
        }
        if stops
            .iter()
            .any(|stop| !stop.position.is_finite() || !(0.0..=720.0).contains(&stop.position))
        {
            return Err(WordError("制表位位置超出范围".to_owned()));
        }
        let mut stops = stops;
        stops.sort_by(|left, right| left.position.total_cmp(&right.position));
        let converted: Vec<docx_parse::TabStop> = stops
            .into_iter()
            .map(|stop| docx_parse::TabStop {
                position: (stop.position * 20.0).round(),
                alignment: match stop.alignment {
                    WordTabAlignment::Left => "left",
                    WordTabAlignment::Center => "center",
                    WordTabAlignment::Right => "right",
                    WordTabAlignment::Decimal => "decimal",
                }
                .to_owned(),
                leader: match stop.leader {
                    WordTabLeader::None => None,
                    WordTabLeader::Dot => Some("dot".to_owned()),
                    WordTabLeader::Hyphen => Some("hyphen".to_owned()),
                    WordTabLeader::Underscore => Some("underscore".to_owned()),
                },
            })
            .collect();
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            formatting.tabs = (!converted.is_empty()).then_some(converted);
            Ok(())
        })
    }

    /// Current paragraph indentation in points.
    pub fn paragraph_indent(&self, index: usize) -> WordParagraphIndent {
        let formatting = self
            .text
            .paragraphs()
            .get(index)
            .copied()
            .and_then(|paragraph| paragraph.formatting.as_ref());
        WordParagraphIndent {
            left: formatting.and_then(|f| f.indent_left).unwrap_or(0.0) / 20.0,
            right: formatting.and_then(|f| f.indent_right).unwrap_or(0.0) / 20.0,
            first_line: formatting.and_then(|f| f.indent_first_line).unwrap_or(0.0) / 20.0,
        }
    }

    /// Set left / right / first-line indentation in points.
    pub fn set_paragraph_indent(
        &mut self,
        index: usize,
        indent: WordParagraphIndent,
    ) -> Result<(), WordError> {
        if !indent.left.is_finite()
            || !indent.right.is_finite()
            || !indent.first_line.is_finite()
            || !(0.0..=720.0).contains(&indent.left)
            || !(0.0..=720.0).contains(&indent.right)
            || !(-360.0..=360.0).contains(&indent.first_line)
        {
            return Err(WordError("段落缩进超出范围".to_owned()));
        }
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            let left = (indent.left * 20.0).round();
            let right = (indent.right * 20.0).round();
            let first = (indent.first_line * 20.0).round();
            formatting.indent_left = (left != 0.0).then_some(left);
            formatting.indent_right = (right != 0.0).then_some(right);
            formatting.indent_left_chars = None;
            formatting.indent_right_chars = None;
            formatting.indent_first_line_chars = None;
            formatting.hanging_indent_chars = None;
            if first > 0.0 {
                formatting.indent_first_line = Some(first);
                formatting.hanging_indent = None;
            } else if first < 0.0 {
                formatting.indent_first_line = Some(first);
                formatting.hanging_indent = Some(true);
            } else {
                formatting.indent_first_line = None;
                formatting.hanging_indent = None;
            }
            Ok(())
        })
    }

    /// Whether a paragraph asks to stay on the same page as the next one.
    pub fn paragraph_keep_with_next(&self, index: usize) -> bool {
        self.text
            .paragraphs()
            .get(index)
            .copied()
            .and_then(|paragraph| paragraph.formatting.as_ref())
            .and_then(|formatting| formatting.keep_next)
            .unwrap_or(false)
    }

    /// Toggle keeping a paragraph with the next one.
    pub fn set_paragraph_keep_with_next(
        &mut self,
        index: usize,
        enabled: bool,
    ) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            formatting.keep_next = Some(enabled);
            Ok(())
        })
    }

    /// Whether a paragraph avoids splitting across pages.
    pub fn paragraph_keep_lines_together(&self, index: usize) -> bool {
        self.text
            .paragraphs()
            .get(index)
            .copied()
            .and_then(|paragraph| paragraph.formatting.as_ref())
            .and_then(|formatting| formatting.keep_lines)
            .unwrap_or(false)
    }

    /// Toggle keeping all lines of a paragraph on one page.
    pub fn set_paragraph_keep_lines_together(
        &mut self,
        index: usize,
        enabled: bool,
    ) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            formatting.keep_lines = Some(enabled);
            Ok(())
        })
    }

    /// Whether widow / orphan control is enabled (enabled by default).
    pub fn paragraph_widow_control(&self, index: usize) -> bool {
        self.text
            .paragraphs()
            .get(index)
            .copied()
            .and_then(|paragraph| paragraph.formatting.as_ref())
            .and_then(|formatting| formatting.widow_control)
            .unwrap_or(true)
    }

    /// Enable or disable widow / orphan control on a paragraph.
    pub fn set_paragraph_widow_control(
        &mut self,
        index: usize,
        enabled: bool,
    ) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            formatting.widow_control = Some(enabled);
            Ok(())
        })
    }

    /// Accept or reject a tracked revision by its BetterOffice revision id.
    pub fn resolve_revision(&mut self, revision_id: &str, accept: bool) -> Result<(), WordError> {
        let changed = {
            let model = self.text.model_mut();
            resolve_revision_in_blocks(&mut model.body.content, revision_id, accept)?
        };
        if !changed {
            return Err(WordError("修订不存在".to_owned()));
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Apply run-level formatting to a character range (`start..end`, char offsets)
    /// inside one paragraph, splitting runs at the range edges.
    pub fn format_range(
        &mut self,
        index: usize,
        start: usize,
        end: usize,
        patch: WordRunFormat,
    ) -> Result<(), WordError> {
        if let Some(size) = patch.font_size {
            if !size.is_finite() || !(4.0..=96.0).contains(&size) {
                return Err(WordError("字号超出范围".to_owned()));
            }
        }
        let color = patch
            .color
            .as_ref()
            .map(|hex| hex.trim().trim_start_matches('#').to_ascii_uppercase());
        if let Some(rgb) = &color {
            if rgb.len() != 6 || !rgb.chars().all(|ch| ch.is_ascii_hexdigit()) {
                return Err(WordError("颜色格式无效".to_owned()));
            }
        }
        let (start, end) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        if start == end {
            return Err(WordError("选区为空".to_owned()));
        }
        {
            let model = self.text.model_mut();
            let mut seen = 0usize;
            let mut found = None;
            for block in &mut model.body.content {
                let betteroffice_docx::BlockContent::Paragraph(paragraph) = block else {
                    continue;
                };
                if seen == index {
                    found = Some(paragraph);
                    break;
                }
                seen += 1;
            }
            let Some(paragraph) = found else {
                return Err(WordError("段落不存在".to_owned()));
            };
            let paragraph = std::sync::Arc::make_mut(paragraph);
            let total = betteroffice_docx::get_paragraph_text(paragraph)
                .chars()
                .count();
            if end > total {
                return Err(WordError("选区超出段落范围".to_owned()));
            }
            let start_index = split_paragraph_at(paragraph, start)
                .ok_or_else(|| WordError("无法在选区起点拆分文本".to_owned()))?;
            let end_index = split_paragraph_at(paragraph, end)
                .ok_or_else(|| WordError("无法在选区终点拆分文本".to_owned()))?;
            if start_index > end_index {
                return Err(WordError("选区无效".to_owned()));
            }
            for content in &mut paragraph.content[start_index..end_index] {
                let betteroffice_docx::ParagraphContent::Inline(
                    betteroffice_docx::InlineNode::Run(run),
                ) = content
                else {
                    continue;
                };
                if let Some(rgb) = &color {
                    apply_normalized_color(run, rgb)?;
                }
                let formatting = run.formatting.get_or_insert_with(Default::default);
                if let Some(bold) = patch.bold {
                    formatting.bold = Some(bold);
                }
                if let Some(italic) = patch.italic {
                    formatting.italic = Some(italic);
                }
                if let Some(strike) = patch.strike {
                    formatting.strike = Some(strike);
                }
                if let Some(font_size) = patch.font_size {
                    formatting.font_size = Some(font_size);
                }
                if let Some(family) = &patch.font_family {
                    formatting.font_family = family.as_deref().map(font_family_value);
                }
                if let Some(spacing) = patch.character_spacing {
                    formatting.spacing = spacing.map(|spacing| (spacing * 20.0).round());
                }
                if let Some(value) = patch.underline {
                    let underline = serde_json::from_value(serde_json::json!({
                        "style": if value { "single" } else { "none" }
                    }))
                    .map_err(|error| WordError(error.to_string()))?;
                    formatting.underline = Some(underline);
                }
                if let Some(highlight) = &patch.highlight {
                    formatting.shading = match highlight {
                        Some(hex) => Some(paragraph_shading(parse_word_hex(hex)?)),
                        None => None,
                    };
                }
                if let Some(baseline) = patch.baseline {
                    formatting.vert_align = baseline_value(baseline).map(str::to_owned);
                }
                if let Some(caps) = patch.caps {
                    match caps {
                        WordCaps::Normal => {
                            formatting.small_caps = None;
                            formatting.all_caps = None;
                        }
                        WordCaps::SmallCaps => {
                            formatting.small_caps = Some(true);
                            formatting.all_caps = None;
                        }
                        WordCaps::AllCaps => {
                            formatting.all_caps = Some(true);
                            formatting.small_caps = None;
                        }
                    }
                }
                if let Some(hidden) = patch.hidden {
                    formatting.hidden = hidden.then_some(true);
                }
            }
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Add a comment anchored to a whole paragraph, persisted in the DOCX model.
    pub fn add_comment(
        &mut self,
        index: usize,
        text: &str,
        author: &str,
    ) -> Result<u64, WordError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(WordError("批注内容为空".to_owned()));
        }
        let author = if author.trim().is_empty() {
            "Danmo"
        } else {
            author.trim()
        };
        let comment_paragraph: betteroffice_docx::Paragraph =
            serde_json::from_value(serde_json::json!({
                "type": "paragraph",
                "content": [{
                    "type": "run",
                    "content": [{ "type": "text", "text": text }]
                }]
            }))
            .map_err(|error| WordError(error.to_string()))?;
        let comment_id = {
            let model = self.text.model_mut();
            let next = model
                .body
                .comments
                .as_ref()
                .map(|comments| {
                    comments
                        .iter()
                        .map(|comment| comment.id as u64 + 1)
                        .max()
                        .unwrap_or(0)
                })
                .unwrap_or(0);
            let mut seen = 0usize;
            let mut found = None;
            for block in &mut model.body.content {
                let betteroffice_docx::BlockContent::Paragraph(paragraph) = block else {
                    continue;
                };
                if seen == index {
                    found = Some(paragraph);
                    break;
                }
                seen += 1;
            }
            let Some(paragraph) = found else {
                return Err(WordError("段落不存在".to_owned()));
            };
            let paragraph = std::sync::Arc::make_mut(paragraph);
            let id = next as f64;
            let start: betteroffice_docx::ParagraphContent =
                serde_json::from_value(serde_json::json!({
                    "type": "commentRangeStart",
                    "id": id
                }))
                .map_err(|error| WordError(error.to_string()))?;
            let end: betteroffice_docx::ParagraphContent =
                serde_json::from_value(serde_json::json!({
                    "type": "commentRangeEnd",
                    "id": id
                }))
                .map_err(|error| WordError(error.to_string()))?;
            let reference: betteroffice_docx::InlineNode =
                serde_json::from_value(serde_json::json!({
                    "type": "run",
                    "content": [{ "type": "commentReference", "id": id }]
                }))
                .map_err(|error| WordError(error.to_string()))?;
            paragraph.content.insert(0, start);
            paragraph.content.push(end);
            paragraph
                .content
                .push(betteroffice_docx::ParagraphContent::Inline(reference));
            model
                .body
                .comments
                .get_or_insert_with(Vec::new)
                .push(docx_parse::Comment {
                    id,
                    author: author.to_owned(),
                    initials: None,
                    date: None,
                    content: vec![comment_paragraph],
                    parent_id: None,
                    done: Some(false),
                    status: "active".to_owned(),
                    author_id: None,
                    durable_id: None,
                    para_id: None,
                    date_utc: None,
                    palette_index: 0.0,
                    block_content: Vec::new(),
                });
            id as u64
        };
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)?;
        Ok(comment_id)
    }

    /// Resolve or reopen a comment by its review id.
    pub fn set_comment_resolved(
        &mut self,
        comment_id: &str,
        resolved: bool,
    ) -> Result<(), WordError> {
        let mut found = false;
        {
            let model = self.text.model_mut();
            if let Some(comments) = model.body.comments.as_mut() {
                if let Some(comment) = comments
                    .iter_mut()
                    .find(|comment| review::comment_id_string(comment.id) == comment_id)
                {
                    comment.done = Some(resolved);
                    comment.status = if resolved {
                        "resolved".to_owned()
                    } else {
                        "active".to_owned()
                    };
                    found = true;
                }
            }
        }
        if !found {
            return Err(WordError("批注不存在".to_owned()));
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Delete a comment, its direct replies and its body anchors.
    pub fn delete_comment(&mut self, comment_id: &str) -> Result<(), WordError> {
        let target_id = {
            let model = self.text.model();
            model.body.comments.as_ref().and_then(|comments| {
                comments
                    .iter()
                    .find(|comment| review::comment_id_string(comment.id) == comment_id)
                    .map(|comment| comment.id)
            })
        };
        let Some(target_id) = target_id else {
            return Err(WordError("批注不存在".to_owned()));
        };
        {
            let model = self.text.model_mut();
            if let Some(comments) = model.body.comments.as_mut() {
                comments.retain(|comment| {
                    comment.id != target_id && comment.parent_id != Some(target_id)
                });
            }
            remove_comment_anchors(&mut model.body.content, target_id);
            let remaining: Vec<f64> = model
                .body
                .comments
                .as_ref()
                .map(|comments| comments.iter().map(|comment| comment.id).collect())
                .unwrap_or_default();
            docx_parse::remove_orphan_comment_ranges(&mut model.body.content, &remaining);
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Replace the body of an existing comment.
    pub fn edit_comment(&mut self, comment_id: &str, text: &str) -> Result<(), WordError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(WordError("批注内容为空".to_owned()));
        }
        let paragraph = comment_body_paragraph(text)?;
        let mut found = false;
        {
            let model = self.text.model_mut();
            if let Some(comments) = model.body.comments.as_mut() {
                if let Some(comment) = comments
                    .iter_mut()
                    .find(|comment| review::comment_id_string(comment.id) == comment_id)
                {
                    comment.content = vec![paragraph];
                    found = true;
                }
            }
        }
        if !found {
            return Err(WordError("批注不存在".to_owned()));
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Add a reply comment nested under an existing comment.
    pub fn reply_to_comment(
        &mut self,
        comment_id: &str,
        text: &str,
        author: &str,
    ) -> Result<u64, WordError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(WordError("批注内容为空".to_owned()));
        }
        let author = if author.trim().is_empty() {
            "Danmo"
        } else {
            author.trim()
        };
        let paragraph = comment_body_paragraph(text)?;
        let reply_id = {
            let model = self.text.model_mut();
            let parent_id = model
                .body
                .comments
                .as_ref()
                .and_then(|comments| {
                    comments
                        .iter()
                        .find(|comment| review::comment_id_string(comment.id) == comment_id)
                        .map(|comment| comment.id)
                })
                .ok_or_else(|| WordError("批注不存在".to_owned()))?;
            let next = model
                .body
                .comments
                .as_ref()
                .map(|comments| {
                    comments
                        .iter()
                        .map(|comment| comment.id as u64 + 1)
                        .max()
                        .unwrap_or(0)
                })
                .unwrap_or(0);
            let id = next as f64;
            model
                .body
                .comments
                .get_or_insert_with(Vec::new)
                .push(docx_parse::Comment {
                    id,
                    author: author.to_owned(),
                    initials: None,
                    date: None,
                    content: vec![paragraph],
                    parent_id: Some(parent_id),
                    done: Some(false),
                    status: "active".to_owned(),
                    author_id: None,
                    durable_id: None,
                    para_id: None,
                    date_utc: None,
                    palette_index: 0.0,
                    block_content: Vec::new(),
                });
            id as u64
        };
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)?;
        Ok(reply_id)
    }

    /// Effective run formatting at a character offset inside a paragraph.
    pub fn format_at(&self, index: usize, char_offset: usize) -> Option<WordRunFormat> {
        let paragraphs = self.text.paragraphs();
        let paragraph = *paragraphs.get(index)?;
        let mut offset = 0usize;
        for content in &paragraph.content {
            let betteroffice_docx::ParagraphContent::Inline(betteroffice_docx::InlineNode::Run(
                run,
            )) = content
            else {
                continue;
            };
            let len = run_text_len(run);
            if char_offset < offset + len {
                let formatting = run.formatting.clone().unwrap_or_default();
                return Some(WordRunFormat {
                    bold: formatting.bold,
                    italic: formatting.italic,
                    underline: formatting
                        .underline
                        .as_ref()
                        .map(|value| !value.style.is_empty() && value.style != "none"),
                    strike: formatting.strike,
                    font_size: formatting.font_size,
                    color: formatting.color.and_then(|color| color.rgb),
                    ..Default::default()
                });
            }
            offset += len;
        }
        None
    }

    /// The final section's page orientation and margins.
    pub fn page_setup(&self) -> WordPageSetup {
        let defaults = docx_parse::section::default_section_properties();
        let authored = self.text.body().final_section_properties.as_ref();
        let width = authored
            .and_then(|props| props.page_width)
            .or(defaults.page_width)
            .unwrap_or(12_240.0);
        let height = authored
            .and_then(|props| props.page_height)
            .or(defaults.page_height)
            .unwrap_or(15_840.0);
        let landscape = authored
            .and_then(|props| props.orientation.as_deref())
            .map(|orientation| orientation == "landscape")
            .unwrap_or(width > height);
        WordPageSetup {
            landscape,
            margin_top: authored
                .and_then(|props| props.margin_top)
                .or(defaults.margin_top)
                .unwrap_or(1_440.0),
            margin_bottom: authored
                .and_then(|props| props.margin_bottom)
                .or(defaults.margin_bottom)
                .unwrap_or(1_440.0),
            margin_left: authored
                .and_then(|props| props.margin_left)
                .or(defaults.margin_left)
                .unwrap_or(1_440.0),
            margin_right: authored
                .and_then(|props| props.margin_right)
                .or(defaults.margin_right)
                .unwrap_or(1_440.0),
        }
    }

    /// Recognized paper size of the final section, when it matches a preset.
    pub fn paper_size(&self) -> Option<WordPaperSize> {
        let defaults = docx_parse::section::default_section_properties();
        let authored = self.text.body().final_section_properties.as_ref();
        let width = authored
            .and_then(|props| props.page_width)
            .or(defaults.page_width)
            .unwrap_or(12_240.0);
        let height = authored
            .and_then(|props| props.page_height)
            .or(defaults.page_height)
            .unwrap_or(15_840.0);
        let short = width.min(height);
        let long = width.max(height);
        [
            WordPaperSize::A3,
            WordPaperSize::A4,
            WordPaperSize::A5,
            WordPaperSize::Letter,
            WordPaperSize::Legal,
        ]
        .into_iter()
        .find(|size| {
            let (preset_w, preset_h) = size.dimensions();
            (short - preset_w).abs() <= 8.0 && (long - preset_h).abs() <= 8.0
        })
    }

    /// Switch every section to a paper size, keeping the current orientation.
    pub fn set_page_size(&mut self, size: WordPaperSize) -> Result<(), WordError> {
        let landscape = self.page_setup().landscape;
        let (width, height) = size.dimensions();
        let (width, height) = if landscape {
            (height, width)
        } else {
            (width, height)
        };
        self.update_section_properties(|props| {
            props.page_width = Some(width);
            props.page_height = Some(height);
            props.orientation = Some(if landscape { "landscape" } else { "portrait" }.to_owned());
        });
        self.save_and_reload()
    }

    /// Page number display format of the final section.
    pub fn page_number_format(&self) -> WordPageNumberFormat {
        let value = self
            .text
            .body()
            .final_section_properties
            .as_ref()
            .and_then(|props| props.page_numbering.as_ref())
            .and_then(|numbering| numbering.format.as_deref());
        WordPageNumberFormat::from_str(value)
    }

    /// Set the page number display format on every section.
    pub fn set_page_number_format(
        &mut self,
        format: WordPageNumberFormat,
    ) -> Result<(), WordError> {
        self.update_section_properties(|props| {
            let numbering = props.page_numbering.get_or_insert_with(Default::default);
            numbering.format = Some(format.as_str().to_owned());
        });
        self.save_and_reload()
    }

    /// Explicit starting page number of the final section, when set.
    pub fn page_number_start(&self) -> Option<u32> {
        self.text
            .body()
            .final_section_properties
            .as_ref()
            .and_then(|props| props.page_numbering.as_ref())
            .and_then(|numbering| numbering.start)
            .map(|start| start.round() as u32)
    }

    /// Restart page numbering at `start` (1–32767) on every section, or clear the
    /// explicit start with `None`.
    pub fn set_page_number_start(&mut self, start: Option<u32>) -> Result<(), WordError> {
        if let Some(start) = start {
            if !(1..=32_767).contains(&start) {
                return Err(WordError("起始页码需在 1 到 32767 之间".to_owned()));
            }
        }
        self.update_section_properties(|props| {
            let numbering = props.page_numbering.get_or_insert_with(Default::default);
            numbering.start = start.map(f64::from);
        });
        self.save_and_reload()
    }

    /// Vertical alignment of body text on the final section's pages.
    pub fn section_vertical_alignment(&self) -> WordSectionVerticalAlignment {
        match self
            .text
            .body()
            .final_section_properties
            .as_ref()
            .and_then(|props| props.vertical_align.as_deref())
        {
            Some("center") => WordSectionVerticalAlignment::Center,
            Some("bottom") => WordSectionVerticalAlignment::Bottom,
            Some("both") => WordSectionVerticalAlignment::Both,
            _ => WordSectionVerticalAlignment::Top,
        }
    }

    /// Set body vertical alignment on every section.
    pub fn set_section_vertical_alignment(
        &mut self,
        alignment: WordSectionVerticalAlignment,
    ) -> Result<(), WordError> {
        let value = match alignment {
            WordSectionVerticalAlignment::Top => "top",
            WordSectionVerticalAlignment::Center => "center",
            WordSectionVerticalAlignment::Bottom => "bottom",
            WordSectionVerticalAlignment::Both => "both",
        };
        self.update_section_properties(|props| {
            props.vertical_align = Some(value.to_owned());
        });
        self.save_and_reload()
    }

    /// Number of equal columns used by the final section (at least 1).
    pub fn section_columns(&self) -> usize {
        let defaults = docx_parse::section::default_section_properties();
        self.text
            .body()
            .final_section_properties
            .as_ref()
            .and_then(|props| props.column_count)
            .or(defaults.column_count)
            .map(|count| count.round().max(1.0) as usize)
            .unwrap_or(1)
    }

    /// Set the number of equal text columns (1–4) on every section.
    pub fn set_section_columns(&mut self, count: u8) -> Result<(), WordError> {
        if !(1..=4).contains(&count) {
            return Err(WordError("分栏数需在 1 到 4 之间".to_owned()));
        }
        self.update_section_properties(|props| {
            props.column_count = Some(f64::from(count));
            props.equal_width = Some(true);
            props.columns = None;
            props.separator = Some(false);
        });
        self.save_and_reload()
    }

    /// Space between equal columns in points (default 36 pt).
    pub fn section_column_spacing(&self) -> f64 {
        let defaults = docx_parse::section::default_section_properties();
        self.text
            .body()
            .final_section_properties
            .as_ref()
            .and_then(|props| props.column_space)
            .or(defaults.column_space)
            .unwrap_or(720.0)
            / 20.0
    }

    /// Set equal-column spacing in points (0–288 pt) on every section.
    pub fn set_section_column_spacing(&mut self, points: f64) -> Result<(), WordError> {
        if !points.is_finite() || !(0.0..=288.0).contains(&points) {
            return Err(WordError("栏间距超出范围".to_owned()));
        }
        self.update_section_properties(|props| {
            props.column_space = Some((points * 20.0).round());
            props.equal_width = Some(true);
            props.columns = None;
        });
        self.save_and_reload()
    }

    /// Whether a vertical separator line is drawn between columns.
    pub fn section_column_separator(&self) -> bool {
        self.text
            .body()
            .final_section_properties
            .as_ref()
            .and_then(|props| props.separator)
            .unwrap_or(false)
    }

    /// Show or hide the vertical line between columns on every section.
    pub fn set_section_column_separator(&mut self, enabled: bool) -> Result<(), WordError> {
        self.update_section_properties(|props| {
            props.separator = Some(enabled);
        });
        self.save_and_reload()
    }

    /// Apply a thin / thick box border or clear page borders on every section.
    pub fn set_page_border(&mut self, preset: WordPageBorder) -> Result<(), WordError> {
        self.update_section_properties(|props| {
            props.page_borders = match preset {
                WordPageBorder::None => None,
                WordPageBorder::Thin | WordPageBorder::Thick => {
                    let size = if preset == WordPageBorder::Thick {
                        18.0
                    } else {
                        6.0
                    };
                    let color = if preset == WordPageBorder::Thick {
                        "404040"
                    } else {
                        "808080"
                    };
                    let border = || docx_parse::BorderSpec {
                        style: "single".to_owned(),
                        color: Some(docx_parse::ColorValue {
                            rgb: Some(color.to_owned()),
                            ..Default::default()
                        }),
                        size: Some(size),
                        space: Some(24.0),
                        shadow: None,
                        frame: None,
                    };
                    Some(docx_parse::PageBorders {
                        top: Some(border()),
                        bottom: Some(border()),
                        left: Some(border()),
                        right: Some(border()),
                        display: Some("allPages".to_owned()),
                        offset_from: Some("page".to_owned()),
                        z_order: Some("front".to_owned()),
                    })
                }
            };
        });
        self.save_and_reload()
    }

    /// Switch the document's sections between portrait and landscape, swapping
    /// the page dimensions so the current paper size is kept.
    pub fn set_page_orientation(&mut self, landscape: bool) -> Result<(), WordError> {
        let mut changed = false;
        self.update_section_properties(|props| {
            let width = props.page_width.unwrap_or(12_240.0);
            let height = props.page_height.unwrap_or(15_840.0);
            let current = props
                .orientation
                .as_deref()
                .map(|orientation| orientation == "landscape")
                .unwrap_or(width > height);
            if current != landscape {
                let (width, height) = if landscape == (width < height) {
                    (height, width)
                } else {
                    (width, height)
                };
                props.page_width = Some(width);
                props.page_height = Some(height);
            }
            let orientation = if landscape { "landscape" } else { "portrait" };
            if props.orientation.as_deref() != Some(orientation) {
                props.orientation = Some(orientation.to_owned());
                changed = true;
            }
        });
        if !changed {
            return Ok(());
        }
        self.save_and_reload()
    }

    /// Set the same margin on all four sides of every section, in twips.
    pub fn set_page_margins(&mut self, margin: f64) -> Result<(), WordError> {
        if !margin.is_finite() || !(0.0..=7_200.0).contains(&margin) {
            return Err(WordError("页边距超出范围".to_owned()));
        }
        let defaults = docx_parse::section::default_section_properties();
        let authored = self.text.body().final_section_properties.as_ref();
        let width = authored
            .and_then(|props| props.page_width)
            .or(defaults.page_width)
            .unwrap_or(12_240.0);
        let height = authored
            .and_then(|props| props.page_height)
            .or(defaults.page_height)
            .unwrap_or(15_840.0);
        if margin * 2.0 >= width || margin * 2.0 >= height {
            return Err(WordError("页边距过大，页面没有可用区域".to_owned()));
        }
        let setup = self.page_setup();
        if setup.margin_top == margin
            && setup.margin_bottom == margin
            && setup.margin_left == margin
            && setup.margin_right == margin
        {
            return Ok(());
        }
        self.update_section_properties(|props| {
            props.margin_top = Some(margin);
            props.margin_bottom = Some(margin);
            props.margin_left = Some(margin);
            props.margin_right = Some(margin);
        });
        self.save_and_reload()
    }

    fn update_section_properties(
        &mut self,
        mut update: impl FnMut(&mut betteroffice_docx::SectionProperties),
    ) {
        let model = self.text.model_mut();
        if model.body.final_section_properties.is_none() {
            model.body.final_section_properties =
                Some(docx_parse::section::default_section_properties());
        }
        if let Some(props) = &mut model.body.final_section_properties {
            update(props);
        }
        for block in &mut model.body.content {
            let betteroffice_docx::BlockContent::Paragraph(paragraph) = block else {
                continue;
            };
            if let Some(props) = &mut std::sync::Arc::make_mut(paragraph).section_properties {
                update(props);
            }
        }
    }

    fn save_and_reload(&mut self) -> Result<(), WordError> {
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Highlight fill of a paragraph's first run as `#rrggbb`.
    pub fn paragraph_highlight(&self, index: usize) -> Option<String> {
        let paragraph = *self.text.paragraphs().get(index)?;
        paragraph_runs(paragraph).into_iter().find_map(|run| {
            let rgb = run
                .formatting
                .as_ref()?
                .shading
                .as_ref()?
                .fill
                .as_ref()?
                .rgb
                .as_deref()?;
            Some(format!(
                "#{}",
                rgb.trim_start_matches('#').to_ascii_lowercase()
            ))
        })
    }

    /// Baseline of a paragraph's first run.
    pub fn paragraph_baseline(&self, index: usize) -> WordBaseline {
        let Some(paragraph) = self.text.paragraphs().get(index).copied() else {
            return WordBaseline::Normal;
        };
        let value = paragraph_runs(paragraph)
            .into_iter()
            .find_map(|run| run.formatting.as_ref()?.vert_align.as_deref());
        match value {
            Some("superscript") => WordBaseline::Superscript,
            Some("subscript") => WordBaseline::Subscript,
            _ => WordBaseline::Normal,
        }
    }

    /// Capitalization effect of a paragraph's first run.
    pub fn paragraph_caps(&self, index: usize) -> WordCaps {
        let Some(paragraph) = self.text.paragraphs().get(index).copied() else {
            return WordCaps::Normal;
        };
        let formatting = paragraph_runs(paragraph)
            .into_iter()
            .find_map(|run| run.formatting.as_ref());
        let Some(formatting) = formatting else {
            return WordCaps::Normal;
        };
        if formatting.small_caps == Some(true) {
            WordCaps::SmallCaps
        } else if formatting.all_caps == Some(true) {
            WordCaps::AllCaps
        } else {
            WordCaps::Normal
        }
    }

    /// Whether a paragraph's text is hidden.
    pub fn paragraph_hidden(&self, index: usize) -> bool {
        self.text
            .paragraphs()
            .get(index)
            .copied()
            .and_then(|paragraph| {
                paragraph_runs(paragraph)
                    .into_iter()
                    .find_map(|run| run.formatting.as_ref()?.hidden)
            })
            .unwrap_or(false)
    }

    /// Set or clear small caps / all caps on every run of a paragraph.
    pub fn set_paragraph_caps(&mut self, index: usize, caps: WordCaps) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            for run in paragraph_runs_mut(paragraph) {
                let formatting = run.formatting.get_or_insert_with(Default::default);
                match caps {
                    WordCaps::Normal => {
                        formatting.small_caps = None;
                        formatting.all_caps = None;
                    }
                    WordCaps::SmallCaps => {
                        formatting.small_caps = Some(true);
                        formatting.all_caps = None;
                    }
                    WordCaps::AllCaps => {
                        formatting.all_caps = Some(true);
                        formatting.small_caps = None;
                    }
                }
            }
            Ok(())
        })
    }

    /// Hide or show every run of a paragraph.
    pub fn set_paragraph_hidden(&mut self, index: usize, hidden: bool) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            for run in paragraph_runs_mut(paragraph) {
                let formatting = run.formatting.get_or_insert_with(Default::default);
                formatting.hidden = hidden.then_some(true);
            }
            Ok(())
        })
    }

    /// Paragraph styles available in the document's style definitions.
    pub fn paragraph_styles(&self) -> Vec<WordStyleInfo> {
        let Some(styles) = self.text.model().styles.as_ref() else {
            return Vec::new();
        };
        styles
            .styles
            .iter()
            .filter(|style| style.style_type == "paragraph" && style.hidden != Some(true))
            .map(|style| WordStyleInfo {
                id: style.style_id.clone(),
                name: style.name.clone().unwrap_or_else(|| style.style_id.clone()),
            })
            .collect()
    }

    /// Background shading fill of a paragraph as `#rrggbb`.
    pub fn paragraph_shading(&self, index: usize) -> Option<String> {
        let paragraph = *self.text.paragraphs().get(index)?;
        let rgb = paragraph
            .formatting
            .as_ref()?
            .shading
            .as_ref()?
            .fill
            .as_ref()?
            .rgb
            .as_deref()?;
        Some(format!(
            "#{}",
            rgb.trim_start_matches('#').to_ascii_lowercase()
        ))
    }

    /// Set or clear background shading on every run of a paragraph.
    pub fn set_paragraph_highlight(
        &mut self,
        index: usize,
        highlight: Option<&str>,
    ) -> Result<(), WordError> {
        let color = highlight.map(parse_word_hex).transpose()?;
        self.mutate_paragraph(index, move |paragraph| {
            for run in paragraph_runs_mut(paragraph) {
                let formatting = run.formatting.get_or_insert_with(Default::default);
                formatting.shading = color
                    .as_deref()
                    .map(|rgb| paragraph_shading(rgb.to_owned()));
            }
            Ok(())
        })
    }

    /// Set or clear the baseline offset on every run of a paragraph.
    pub fn set_paragraph_baseline(
        &mut self,
        index: usize,
        baseline: WordBaseline,
    ) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            for run in paragraph_runs_mut(paragraph) {
                let formatting = run.formatting.get_or_insert_with(Default::default);
                formatting.vert_align = baseline_value(baseline).map(str::to_owned);
            }
            Ok(())
        })
    }

    /// Apply or clear paragraph shading in the paragraph properties.
    pub fn set_paragraph_shading(
        &mut self,
        index: usize,
        fill: Option<&str>,
    ) -> Result<(), WordError> {
        let color = fill.map(parse_word_hex).transpose()?;
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            formatting.shading = color
                .as_deref()
                .map(|rgb| paragraph_shading(rgb.to_owned()));
            Ok(())
        })
    }

    /// Apply a border preset to a paragraph.
    pub fn set_paragraph_borders(
        &mut self,
        index: usize,
        preset: WordParagraphBorder,
    ) -> Result<(), WordError> {
        self.mutate_paragraph(index, move |paragraph| {
            let formatting = paragraph.formatting.get_or_insert_with(Default::default);
            formatting.borders = match preset {
                WordParagraphBorder::None => None,
                WordParagraphBorder::Box => Some(docx_parse::Borders {
                    top: Some(paragraph_border()),
                    bottom: Some(paragraph_border()),
                    left: Some(paragraph_border()),
                    right: Some(paragraph_border()),
                    ..Default::default()
                }),
                WordParagraphBorder::Bottom => Some(docx_parse::Borders {
                    bottom: Some(paragraph_border()),
                    ..Default::default()
                }),
            };
            Ok(())
        })
    }

    /// Set a paragraph's style (`Normal`, `Title`, `Heading1` …).
    pub fn set_paragraph_style(&mut self, index: usize, style: &str) -> Result<(), WordError> {
        let style = style.to_owned();
        self.mutate_paragraph(index, move |paragraph| {
            paragraph
                .formatting
                .get_or_insert_with(Default::default)
                .style_id = Some(style);
            Ok(())
        })
    }

    /// Insert a paragraph before or after `index`.
    pub fn insert_paragraph(
        &mut self,
        index: usize,
        before: bool,
        text: &str,
    ) -> Result<(), WordError> {
        self.insert_paragraph_with_style(index, before, text, None)
            .map(|_| ())
    }

    /// Insert a paragraph before or after `index` and return the new
    /// paragraph's index in `paragraph_entries` order. `index` uses the
    /// same space as `paragraph_entries` / `set_paragraph_text` (table-cell
    /// and content-control paragraphs included); the new block-level paragraph
    /// lands before/after the top-level block containing `index`.
    /// `index == paragraph count` with `before == false` appends at the end.
    pub fn insert_paragraph_with_style(
        &mut self,
        index: usize,
        before: bool,
        text: &str,
        style: Option<&str>,
    ) -> Result<usize, WordError> {
        let new_index = {
            let model = self.text.model_mut();
            let total = collected_paragraph_count(&model.body.content);
            if index > total || (index == total && before) {
                return Err(WordError("段落不存在".to_owned()));
            }
            let (position, new_index) = if index == total {
                (model.body.content.len(), total)
            } else {
                let mut seen = 0usize;
                let mut found = None;
                for (position, block) in model.body.content.iter().enumerate() {
                    let count = collected_paragraph_count(std::slice::from_ref(block));
                    if index < seen + count {
                        found = Some((position, seen, count));
                        break;
                    }
                    seen += count;
                }
                let (position, seen, count) =
                    found.ok_or_else(|| WordError("段落不存在".to_owned()))?;
                if before {
                    (position, seen)
                } else {
                    (position + 1, seen + count)
                }
            };
            let mut paragraph_json = serde_json::json!({
                "type": "paragraph",
                "content": [{
                    "type": "run",
                    "content": [{ "type": "text", "text": text }]
                }]
            });
            if let Some(style) = style.map(str::trim).filter(|style| !style.is_empty()) {
                paragraph_json["formatting"] = serde_json::json!({ "styleId": style });
            }
            let paragraph: betteroffice_docx::Paragraph = serde_json::from_value(paragraph_json)
                .map_err(|error| WordError(error.to_string()))?;
            model.body.content.insert(
                position,
                betteroffice_docx::BlockContent::Paragraph(std::sync::Arc::new(paragraph)),
            );
            new_index
        };
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)?;
        Ok(new_index)
    }

    /// Insert a paragraph containing a single hyperlink before or after `index`.
    pub fn insert_hyperlink_paragraph(
        &mut self,
        index: usize,
        before: bool,
        text: &str,
        url: &str,
    ) -> Result<(), WordError> {
        if text.trim().is_empty() {
            return Err(WordError("链接文字不能为空".to_owned()));
        }
        let href = docx_parse::sanitize_href(Some(url.trim()))
            .ok_or_else(|| WordError("链接地址无效".to_owned()))?;
        let paragraph_json = serde_json::json!({
            "type": "paragraph",
            "content": [{
                "type": "hyperlink",
                "href": href,
                "children": [{
                    "type": "run",
                    "content": [{ "type": "text", "text": text }]
                }]
            }]
        });
        let paragraph: betteroffice_docx::Paragraph =
            serde_json::from_value(paragraph_json).map_err(|error| WordError(error.to_string()))?;
        {
            let model = self.text.model_mut();
            let mut seen = 0usize;
            let mut at = None;
            for (position, block) in model.body.content.iter().enumerate() {
                if matches!(block, betteroffice_docx::BlockContent::Paragraph(_)) {
                    if seen == index {
                        at = Some(position);
                        break;
                    }
                    seen += 1;
                }
            }
            let Some(position) = at else {
                return Err(WordError("段落不存在".to_owned()));
            };
            model.body.content.insert(
                if before { position } else { position + 1 },
                betteroffice_docx::BlockContent::Paragraph(std::sync::Arc::new(paragraph)),
            );
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Insert an empty rows × cols table before or after a paragraph.
    pub fn insert_table(
        &mut self,
        index: usize,
        before: bool,
        rows: usize,
        cols: usize,
    ) -> Result<(), WordError> {
        if rows == 0 || cols == 0 || rows > 20 || cols > 12 {
            return Err(WordError("表格尺寸超出范围".to_owned()));
        }
        let cell = serde_json::json!({
            "type": "tableCell",
            "content": [{
                "type": "paragraph",
                "content": []
            }]
        });
        let table_json = serde_json::json!({
            "type": "table",
            "rows": (0..rows).map(|_| serde_json::json!({
                "type": "tableRow",
                "cells": vec![cell.clone(); cols]
            })).collect::<Vec<_>>()
        });
        let table: betteroffice_docx::Table =
            serde_json::from_value(table_json).map_err(|error| WordError(error.to_string()))?;
        {
            let model = self.text.model_mut();
            let mut seen = 0usize;
            let mut at = None;
            for (position, block) in model.body.content.iter().enumerate() {
                if matches!(block, betteroffice_docx::BlockContent::Paragraph(_)) {
                    if seen == index {
                        at = Some(position);
                        break;
                    }
                    seen += 1;
                }
            }
            let Some(position) = at else {
                return Err(WordError("段落不存在".to_owned()));
            };
            model.body.content.insert(
                if before { position } else { position + 1 },
                betteroffice_docx::BlockContent::Table(std::sync::Arc::new(table)),
            );
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Number of rows and columns in a table, in document order.
    pub fn table_dimensions(&self, table_index: usize) -> Option<(usize, usize)> {
        let table = self.text.tables().get(table_index).copied()?;
        let rows = table.rows.len();
        let cols = table.rows.iter().map(row_grid_columns).max().unwrap_or(0);
        Some((rows, cols))
    }

    /// Locate the table, row and column containing a paragraph, when it is a
    /// direct table cell paragraph.
    pub fn table_cell_of_paragraph(&self, paragraph_index: usize) -> Option<(usize, usize, usize)> {
        let paragraphs = self.text.paragraphs();
        let target = *paragraphs.get(paragraph_index)?;
        let mut counter = 0usize;
        locate_table_cell(&self.text.body().content, target, &mut counter)
    }

    fn mutate_table(
        &mut self,
        table_index: usize,
        mutate: impl FnOnce(&mut betteroffice_docx::Table) -> Result<(), WordError>,
    ) -> Result<(), WordError> {
        {
            let model = self.text.model_mut();
            let mut counter = 0usize;
            let Some(table) = find_table_mut(&mut model.body.content, table_index, &mut counter)
            else {
                return Err(WordError("表格不存在".to_owned()));
            };
            mutate(table)?;
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    fn empty_table_cell() -> Result<betteroffice_docx::TableCell, WordError> {
        serde_json::from_value(serde_json::json!({
            "type": "tableCell",
            "content": [{"type": "paragraph", "content": []}]
        }))
        .map_err(|error| WordError(error.to_string()))
    }

    /// Insert an empty row before or after `row_index` in a table.
    pub fn insert_table_row(
        &mut self,
        table_index: usize,
        row_index: usize,
        before: bool,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            let Some(template_row) = table.rows.get(row_index) else {
                return Err(WordError("表格行不存在".to_owned()));
            };
            if table.rows.len() >= 500 {
                return Err(WordError("表格行数超出范围".to_owned()));
            }
            let cols = table
                .rows
                .iter()
                .map(|row| row.cells.len())
                .max()
                .unwrap_or(1)
                .max(1);
            let node_type = template_row.node_type.clone();
            let mut cells = Vec::with_capacity(cols);
            for _ in 0..cols {
                cells.push(Self::empty_table_cell()?);
            }
            let row = betteroffice_docx::TableRow {
                node_type,
                extra_attributes: None,
                formatting: None,
                property_changes: None,
                structural_change: None,
                cells,
                leading_bookmarks: None,
                trailing_bookmarks: None,
            };
            let at = if before { row_index } else { row_index + 1 };
            table.rows.insert(at, row);
            Ok(())
        })
    }

    /// Plain text of the default header, when the document has one.
    pub fn header_text(&self) -> Option<String> {
        let reference = self.header_footer_reference_id(false, "default");
        header_footer_text_of_kind(&self.text.model().headers, "default", reference.as_deref())
    }

    /// Plain text of the default footer, when the document has one.
    pub fn footer_text(&self) -> Option<String> {
        let reference = self.header_footer_reference_id(true, "default");
        header_footer_text_of_kind(&self.text.model().footers, "default", reference.as_deref())
    }

    /// Whether every section uses a different first-page header / footer.
    pub fn title_page(&self) -> bool {
        self.text
            .body()
            .final_section_properties
            .as_ref()
            .and_then(|props| props.title_pg)
            .unwrap_or(false)
    }

    fn header_footer_reference_id(&self, footer: bool, kind: &str) -> Option<String> {
        let props = self.text.body().final_section_properties.as_ref()?;
        let references = if footer {
            props.footer_references.as_ref()
        } else {
            props.header_references.as_ref()
        }?;
        references
            .iter()
            .find(|reference| reference.reference_type == kind)
            .map(|reference| reference.relationship_id.clone())
    }

    /// Plain text of the first-page header, when one exists.
    pub fn first_page_header_text(&self) -> Option<String> {
        let reference = self.header_footer_reference_id(false, "first");
        header_footer_text_of_kind(&self.text.model().headers, "first", reference.as_deref())
    }

    /// Plain text of the first-page footer, when one exists.
    pub fn first_page_footer_text(&self) -> Option<String> {
        let reference = self.header_footer_reference_id(true, "first");
        header_footer_text_of_kind(&self.text.model().footers, "first", reference.as_deref())
    }

    /// Set the first-page header text and enable title-page headers on every section.
    pub fn set_first_page_header_text(&mut self, text: &str) -> Result<(), WordError> {
        self.set_header_footer_text_kind(false, "first", text)
    }

    /// Set the first-page footer text and enable title-page footers on every section.
    pub fn set_first_page_footer_text(&mut self, text: &str) -> Result<(), WordError> {
        self.set_header_footer_text_kind(true, "first", text)
    }

    /// Whether different odd and even page headers / footers are enabled.
    pub fn even_odd_headers(&self) -> bool {
        self.text
            .body()
            .final_section_properties
            .as_ref()
            .and_then(|props| props.even_and_odd_headers)
            .unwrap_or(false)
    }

    /// Plain text of the even-page header, when one exists.
    pub fn even_page_header_text(&self) -> Option<String> {
        let reference = self.header_footer_reference_id(false, "even");
        header_footer_text_of_kind(&self.text.model().headers, "even", reference.as_deref())
    }

    /// Plain text of the even-page footer, when one exists.
    pub fn even_page_footer_text(&self) -> Option<String> {
        let reference = self.header_footer_reference_id(true, "even");
        header_footer_text_of_kind(&self.text.model().footers, "even", reference.as_deref())
    }

    /// Set the even-page header text and enable odd/even headers on every section.
    pub fn set_even_page_header_text(&mut self, text: &str) -> Result<(), WordError> {
        self.set_header_footer_text_kind(false, "even", text)
    }

    /// Set the even-page footer text and enable odd/even headers on every section.
    pub fn set_even_page_footer_text(&mut self, text: &str) -> Result<(), WordError> {
        self.set_header_footer_text_kind(true, "even", text)
    }

    /// Enable or disable different odd/even page headers on every section.
    pub fn set_even_odd_headers(&mut self, enabled: bool) -> Result<(), WordError> {
        if self.even_odd_headers() == enabled {
            return Ok(());
        }
        self.update_section_properties(|props| {
            props.even_and_odd_headers = if enabled { Some(true) } else { None };
        });
        self.save_and_reload()
    }

    /// Enable or disable different first-page header / footer on every section.
    pub fn set_title_page(&mut self, enabled: bool) -> Result<(), WordError> {
        if self.title_page() == enabled {
            return Ok(());
        }
        self.update_section_properties(|props| {
            props.title_pg = if enabled { Some(true) } else { None };
        });
        self.save_and_reload()
    }

    /// Set the default header text on every section, creating a header part
    /// and relationship when the document does not have one yet.
    pub fn set_header_text(&mut self, text: &str) -> Result<(), WordError> {
        self.set_header_footer_text(false, text)
    }

    /// Set the default footer text on every section, creating a footer part
    /// and relationship when the document does not have one yet.
    pub fn set_footer_text(&mut self, text: &str) -> Result<(), WordError> {
        self.set_header_footer_text(true, text)
    }

    /// Page-number style of the default footer, when it carries PAGE fields.
    pub fn footer_page_number(&self) -> Option<WordPageNumber> {
        let model = self.text.model();
        let (_, story) = model
            .footers
            .iter()
            .find(|(_, story)| story.hdr_ftr_type == "default")
            .or_else(|| model.footers.first())?;
        let mut has_page = false;
        let mut has_total = false;
        let mut text = String::new();
        for block in &story.content {
            let betteroffice_docx::BlockContent::Paragraph(paragraph) = block else {
                continue;
            };
            has_page |= paragraph_has_field(paragraph, "PAGE");
            has_total |= paragraph_has_field(paragraph, "NUMPAGES");
            text.push_str(&betteroffice_docx::get_paragraph_text(paragraph));
        }
        if !has_page {
            return None;
        }
        if has_total {
            if text.contains('第') || text.contains('共') {
                Some(WordPageNumber::ChinesePageOf)
            } else {
                Some(WordPageNumber::PageOf)
            }
        } else {
            Some(WordPageNumber::Number)
        }
    }

    /// Replace the default footer with a centered automatic page number.
    pub fn set_footer_page_number(&mut self, style: WordPageNumber) -> Result<(), WordError> {
        let footer = build_page_number_footer(style)?;
        self.ensure_header_footer_part(true, "default", Some(footer));
        self.save_and_reload()
    }

    /// Remove an automatic page number footer; other footer content is cleared.
    pub fn clear_footer_page_number(&mut self) -> Result<(), WordError> {
        if self.footer_page_number().is_none() {
            return Ok(());
        }
        self.set_footer_text("")
    }

    /// Text of the document watermark, when it has a text watermark.
    pub fn watermark_text(&self) -> Option<String> {
        self.text
            .model()
            .headers
            .iter()
            .find_map(|(_, story)| match &story.watermark {
                Some(docx_parse::vml::Watermark::Text { text, .. }) => Some(text.clone()),
                _ => None,
            })
    }

    /// Set a diagonal, semi-transparent text watermark on the default header.
    pub fn set_watermark_text(&mut self, text: &str) -> Result<(), WordError> {
        let text = text.trim();
        if text.is_empty() {
            return self.clear_watermark();
        }
        let has_header = self
            .text
            .model()
            .headers
            .iter()
            .any(|(_, story)| story.hdr_ftr_type == "default");
        let content = if has_header {
            None
        } else {
            Some(build_paragraphs("\u{200B}")?)
        };
        let relationship_id = self.ensure_header_footer_part(false, "default", content);
        let model = self.text.model_mut();
        let index = model
            .headers
            .iter()
            .position(|(id, _)| id == &relationship_id)
            .or_else(|| {
                model
                    .headers
                    .iter()
                    .position(|(_, story)| story.hdr_ftr_type == "default")
            });
        let Some(index) = index else {
            return Err(WordError("无法创建页眉水印".to_owned()));
        };
        let (_, story) = &mut model.headers[index];
        story.watermark = Some(docx_parse::vml::Watermark::Text {
            text: text.to_owned(),
            font: "Calibri".to_owned(),
            color: "#C0C0C0".to_owned(),
            semitransparent: true,
            layout: "diagonal".to_owned(),
            font_size: Some(72.0),
        });
        story.watermark_box = None;
        self.save_and_reload()
    }

    /// Remove the text watermark from every header.
    pub fn clear_watermark(&mut self) -> Result<(), WordError> {
        let mut changed = false;
        let mut rebuild = Vec::new();
        {
            let model = self.text.model_mut();
            for (index, (_, story)) in model.headers.iter_mut().enumerate() {
                if story.watermark.take().is_some() {
                    changed = true;
                    let text = story
                        .content
                        .iter()
                        .filter_map(|block| match block {
                            betteroffice_docx::BlockContent::Paragraph(paragraph) => {
                                Some(betteroffice_docx::get_paragraph_text(paragraph))
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    rebuild.push((index, text));
                }
                story.watermark_box = None;
            }
        }
        if !changed {
            return Ok(());
        }
        let rebuilt: Vec<(usize, Vec<betteroffice_docx::BlockContent>)> = rebuild
            .into_iter()
            .map(|(index, text)| Ok((index, build_paragraphs(&text)?)))
            .collect::<Result<_, WordError>>()?;
        let model = self.text.model_mut();
        for (index, content) in rebuilt {
            if let Some((_, story)) = model.headers.get_mut(index) {
                story.content = content;
            }
        }
        self.save_and_reload()
    }

    fn set_header_footer_text(&mut self, footer: bool, text: &str) -> Result<(), WordError> {
        self.set_header_footer_text_kind(footer, "default", text)
    }

    fn set_header_footer_text_kind(
        &mut self,
        footer: bool,
        kind: &str,
        text: &str,
    ) -> Result<(), WordError> {
        let paragraphs = build_paragraphs(text)?;
        self.ensure_header_footer_part(footer, kind, Some(paragraphs));
        if kind == "first" {
            self.update_section_properties(|props| {
                props.title_pg = Some(true);
            });
        } else if kind == "even" {
            self.update_section_properties(|props| {
                props.even_and_odd_headers = Some(true);
            });
        }
        self.save_and_reload()
    }

    fn ensure_header_footer_part(
        &mut self,
        footer: bool,
        kind: &str,
        content: Option<Vec<betteroffice_docx::BlockContent>>,
    ) -> String {
        let reference_id = self.header_footer_reference_id(footer, kind);
        let relationship_id = {
            let model = self.text.model_mut();
            let entries = if footer {
                &mut model.footers
            } else {
                &mut model.headers
            };
            let existing = reference_id
                .as_deref()
                .and_then(|id| entries.iter().position(|(entry_id, _)| entry_id == id))
                .or_else(|| {
                    (kind == "default")
                        .then(|| {
                            entries
                                .iter()
                                .position(|(_, story)| story.hdr_ftr_type == kind)
                        })
                        .flatten()
                })
                .or_else(|| (kind == "default" && !entries.is_empty()).then_some(0));
            if let Some(index) = existing {
                let (id, story) = &mut entries[index];
                story.hdr_ftr_type = kind.to_owned();
                if let Some(content) = content {
                    story.content = content;
                }
                id.clone()
            } else {
                let content = content.unwrap_or_default();
                let prefix = if footer { "footer" } else { "header" };
                let relation_type = if footer {
                    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer"
                } else {
                    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header"
                };
                let mut ordinal = 1usize;
                let target = loop {
                    let candidate = format!("{prefix}{ordinal}.xml");
                    if !model
                        .relationships
                        .iter()
                        .any(|(_, relationship)| relationship.target == candidate)
                    {
                        break candidate;
                    }
                    ordinal += 1;
                };
                let mut id_ordinal = 1usize;
                let id = loop {
                    let candidate = format!("rIdDanmo{prefix}{id_ordinal}");
                    if !model.relationships.iter().any(|(existing, relationship)| {
                        existing == &candidate || relationship.id == candidate
                    }) {
                        break candidate;
                    }
                    id_ordinal += 1;
                };
                model.relationships.push((
                    id.clone(),
                    docx_parse::Relationship {
                        id: id.clone(),
                        relationship_type: relation_type.to_owned(),
                        target: target.clone(),
                        target_mode: None,
                    },
                ));
                let story = betteroffice_docx::HeaderFooter {
                    story_type: if footer { "footer" } else { "header" }.to_owned(),
                    hdr_ftr_type: kind.to_owned(),
                    content,
                    custom_root_bindings: Vec::new(),
                    watermark: None,
                    watermark_box: None,
                };
                entries.push((id.clone(), story));
                id
            }
        };
        self.update_section_properties(|props| {
            let references = if footer {
                props.footer_references.get_or_insert_with(Vec::new)
            } else {
                props.header_references.get_or_insert_with(Vec::new)
            };
            if let Some(existing) = references
                .iter_mut()
                .find(|reference| reference.reference_type == kind)
            {
                existing.relationship_id = relationship_id.clone();
            } else {
                references.push(docx_parse::StoryReference {
                    reference_type: kind.to_owned(),
                    relationship_id: relationship_id.clone(),
                });
            }
        });
        relationship_id
    }

    /// Number of inline/floating images in the document body.
    pub fn image_count(&self) -> usize {
        fn count_inline(nodes: &[betteroffice_docx::InlineNode]) -> usize {
            nodes
                .iter()
                .map(|node| match node {
                    betteroffice_docx::InlineNode::Run(run) => run
                        .content
                        .iter()
                        .filter(|content| {
                            matches!(content, betteroffice_docx::RunContent::Drawing { .. })
                        })
                        .count(),
                    betteroffice_docx::InlineNode::Hyperlink(link) => count_inline(
                        link.structured_children
                            .as_deref()
                            .unwrap_or(&link.children),
                    ),
                    _ => 0,
                })
                .sum()
        }
        fn count_blocks(blocks: &[betteroffice_docx::BlockContent]) -> usize {
            blocks
                .iter()
                .map(|block| match block {
                    betteroffice_docx::BlockContent::Paragraph(paragraph) => paragraph
                        .content
                        .iter()
                        .map(|content| match content {
                            betteroffice_docx::ParagraphContent::Inline(inline) => {
                                count_inline(std::slice::from_ref(inline))
                            }
                            _ => 0,
                        })
                        .sum(),
                    betteroffice_docx::BlockContent::Table(table) => table
                        .rows
                        .iter()
                        .flat_map(|row| row.cells.iter())
                        .map(|cell| count_blocks(&cell.content))
                        .sum(),
                    _ => 0,
                })
                .sum()
        }
        count_blocks(&self.text.body().content)
    }

    /// Insert a paragraph containing one inline image before or after \`index\`.
    pub fn insert_image_paragraph(
        &mut self,
        index: usize,
        before: bool,
        bytes: Vec<u8>,
        content_type: &str,
        alt: &str,
    ) -> Result<(), WordError> {
        let mime = content_type.trim().to_ascii_lowercase();
        if !matches!(
            mime.as_str(),
            "image/png" | "image/jpeg" | "image/gif" | "image/bmp" | "image/webp"
        ) {
            return Err(WordError("不支持的图片格式".to_owned()));
        }
        let image =
            image::load_from_memory(&bytes).map_err(|_| WordError("无法读取图片".to_owned()))?;
        let (pixel_width, pixel_height) = (f64::from(image.width()), f64::from(image.height()));
        if pixel_width <= 0.0 || pixel_height <= 0.0 {
            return Err(WordError("图片尺寸无效".to_owned()));
        }
        let max_width = 420.0_f64;
        let max_height = 520.0_f64;
        let scale = 1.0_f64
            .min(max_width / pixel_width)
            .min(max_height / pixel_height);
        let width_emu = (pixel_width * scale * 9525.0).round().max(9525.0);
        let height_emu = (pixel_height * scale * 9525.0).round().max(9525.0);
        let data_url = format!("data:{mime};base64,{}", encode_base64(&bytes));
        let paragraph_json = serde_json::json!({
            "type": "paragraph",
            "content": [{
                "type": "run",
                "content": [{
                    "type": "drawing",
                    "image": {
                        "type": "image",
                        "rId": "",
                        "src": data_url,
                        "mimeType": mime,
                        "alt": alt,
                        "size": { "width": width_emu, "height": height_emu },
                        "wrap": { "type": "inline" },
                        "noChangeAspect": true
                    }
                }]
            }]
        });
        let paragraph: betteroffice_docx::Paragraph =
            serde_json::from_value(paragraph_json).map_err(|error| WordError(error.to_string()))?;
        {
            let model = self.text.model_mut();
            let mut seen = 0usize;
            let mut at = None;
            for (position, block) in model.body.content.iter().enumerate() {
                if matches!(block, betteroffice_docx::BlockContent::Paragraph(_)) {
                    if seen == index {
                        at = Some(position);
                        break;
                    }
                    seen += 1;
                }
            }
            let Some(position) = at else {
                return Err(WordError("段落不存在".to_owned()));
            };
            model.body.content.insert(
                if before { position } else { position + 1 },
                betteroffice_docx::BlockContent::Paragraph(std::sync::Arc::new(paragraph)),
            );
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Read the shading fill of a table cell as `#rrggbb`, when one is set.
    pub fn table_cell_fill(
        &self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
    ) -> Option<String> {
        let mut counter = 0usize;
        let table = find_table(&self.text.body().content, table_index, &mut counter)?;
        let fill = table
            .rows
            .get(row_index)?
            .cells
            .get(col_index)?
            .formatting
            .as_ref()?
            .shading
            .as_ref()?
            .fill
            .as_ref()?
            .rgb
            .as_deref()?;
        Some(format!(
            "#{}",
            fill.trim_start_matches('#').to_ascii_lowercase()
        ))
    }

    /// Set or clear the background shading of one table cell.
    pub fn set_table_cell_shading(
        &mut self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
        fill: Option<&str>,
    ) -> Result<(), WordError> {
        let color = match fill {
            Some(hex) => Some(parse_word_hex(hex)?),
            None => None,
        };
        self.mutate_table(table_index, move |table| {
            let cell = table
                .rows
                .get_mut(row_index)
                .and_then(|row| row.cells.get_mut(col_index))
                .ok_or_else(|| WordError("表格单元格不存在".to_owned()))?;
            let formatting = cell.formatting.get_or_insert_with(Default::default);
            if let Some(color) = color {
                formatting.shading = Some(docx_parse::ShadingProperties {
                    color: Some(docx_parse::ColorValue {
                        auto: Some(true),
                        ..Default::default()
                    }),
                    fill: Some(docx_parse::ColorValue {
                        rgb: Some(color),
                        ..Default::default()
                    }),
                    pattern: Some("clear".to_owned()),
                });
            } else {
                formatting.shading = None;
            }
            Ok(())
        })
    }

    /// Set a table cell's vertical alignment.
    pub fn set_table_cell_vertical_align(
        &mut self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
        alignment: WordCellVerticalAlign,
    ) -> Result<(), WordError> {
        let value = match alignment {
            WordCellVerticalAlign::Top => "top",
            WordCellVerticalAlign::Center => "center",
            WordCellVerticalAlign::Bottom => "bottom",
        };
        self.mutate_table(table_index, move |table| {
            let cell = table
                .rows
                .get_mut(row_index)
                .and_then(|row| row.cells.get_mut(col_index))
                .ok_or_else(|| WordError("表格单元格不存在".to_owned()))?;
            cell.formatting
                .get_or_insert_with(Default::default)
                .vertical_align = Some(value.to_owned());
            Ok(())
        })
    }

    /// Apply a border preset to a table.
    pub fn set_table_borders(
        &mut self,
        table_index: usize,
        preset: WordTableBorders,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            let border = || docx_parse::BorderSpec {
                style: if preset == WordTableBorders::None {
                    "nil".to_owned()
                } else {
                    "single".to_owned()
                },
                color: Some(docx_parse::ColorValue {
                    rgb: Some("808080".to_owned()),
                    ..Default::default()
                }),
                size: Some(4.0),
                space: Some(0.0),
                shadow: None,
                frame: None,
            };
            let outer = preset != WordTableBorders::None;
            let inside = preset == WordTableBorders::All;
            let mut borders = docx_parse::Borders::default();
            borders.top = Some(border());
            borders.bottom = Some(border());
            borders.left = Some(border());
            borders.right = Some(border());
            borders.inside_h = Some(if inside {
                border()
            } else {
                docx_parse::BorderSpec {
                    style: "nil".to_owned(),
                    color: None,
                    size: None,
                    space: None,
                    shadow: None,
                    frame: None,
                }
            });
            borders.inside_v = borders.inside_h.clone();
            if !outer {
                for spec in [
                    &mut borders.top,
                    &mut borders.bottom,
                    &mut borders.left,
                    &mut borders.right,
                ]
                .into_iter()
                .flatten()
                {
                    spec.style = "nil".to_owned();
                    spec.color = None;
                    spec.size = None;
                }
            }
            table
                .formatting
                .get_or_insert_with(Default::default)
                .borders = Some(borders);
            Ok(())
        })
    }

    /// Mark or unmark the first row as a repeating header row.
    pub fn set_table_header_row(
        &mut self,
        table_index: usize,
        header: bool,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            let Some(row) = table.rows.first_mut() else {
                return Err(WordError("表格没有行".to_owned()));
            };
            row.formatting.get_or_insert_with(Default::default).header = Some(header);
            let formatting = table.formatting.get_or_insert_with(Default::default);
            let look = formatting.look.get_or_insert_with(Default::default);
            look.first_row = Some(header);
            Ok(())
        })
    }

    /// Height and rule of a table row in points, when one is set.
    pub fn table_row_height(
        &self,
        table_index: usize,
        row_index: usize,
    ) -> Option<(f64, WordRowHeightRule)> {
        let mut counter = 0usize;
        let table = find_table(&self.text.body().content, table_index, &mut counter)?;
        let formatting = table.rows.get(row_index)?.formatting.as_ref()?;
        let height = formatting.height.as_ref()?;
        let rule = if formatting.height_rule.as_deref() == Some("exact") {
            WordRowHeightRule::Exact
        } else {
            WordRowHeightRule::AtLeast
        };
        Some((height.value / 20.0, rule))
    }

    /// Set a table row height in points with an at-least or exact rule.
    pub fn set_table_row_height(
        &mut self,
        table_index: usize,
        row_index: usize,
        height_pt: f64,
        rule: WordRowHeightRule,
    ) -> Result<(), WordError> {
        if !height_pt.is_finite() || !(4.0..=400.0).contains(&height_pt) {
            return Err(WordError("行高超出范围".to_owned()));
        }
        let rule = match rule {
            WordRowHeightRule::AtLeast => "atLeast",
            WordRowHeightRule::Exact => "exact",
        };
        self.mutate_table(table_index, move |table| {
            let row = table
                .rows
                .get_mut(row_index)
                .ok_or_else(|| WordError("表格行不存在".to_owned()))?;
            let formatting = row.formatting.get_or_insert_with(Default::default);
            formatting.height = Some(docx_parse::TableMeasurement {
                value: (height_pt * 20.0).round(),
                kind: "dxa".to_owned(),
            });
            formatting.height_rule = Some(rule.to_owned());
            Ok(())
        })
    }

    /// Clear a table row height back to automatic.
    pub fn clear_table_row_height(
        &mut self,
        table_index: usize,
        row_index: usize,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            let row = table
                .rows
                .get_mut(row_index)
                .ok_or_else(|| WordError("表格行不存在".to_owned()))?;
            if let Some(formatting) = row.formatting.as_mut() {
                formatting.height = None;
                formatting.height_rule = None;
            }
            Ok(())
        })
    }

    /// Whether a table row is prevented from splitting across pages.
    pub fn table_row_cant_split(&self, table_index: usize, row_index: usize) -> bool {
        let mut counter = 0usize;
        find_table(&self.text.body().content, table_index, &mut counter)
            .and_then(|table| table.rows.get(row_index))
            .and_then(|row| row.formatting.as_ref())
            .and_then(|formatting| formatting.cant_split)
            .unwrap_or(false)
    }

    /// Prevent or allow a table row to split across pages.
    pub fn set_table_row_cant_split(
        &mut self,
        table_index: usize,
        row_index: usize,
        cant_split: bool,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            let row = table
                .rows
                .get_mut(row_index)
                .ok_or_else(|| WordError("表格行不存在".to_owned()))?;
            let formatting = row.formatting.get_or_insert_with(Default::default);
            formatting.cant_split = if cant_split { Some(true) } else { None };
            Ok(())
        })
    }

    /// Uniform cell padding of a table cell in points, when set.
    pub fn table_cell_margin(
        &self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
    ) -> Option<f64> {
        let mut counter = 0usize;
        let table = find_table(&self.text.body().content, table_index, &mut counter)?;
        let margins = table
            .rows
            .get(row_index)?
            .cells
            .get(col_index)?
            .formatting
            .as_ref()?
            .margins
            .as_ref()?;
        margins.top.as_ref().map(|margin| margin.value / 20.0)
    }

    /// Set or clear uniform cell padding on one table cell in points.
    pub fn set_table_cell_margin(
        &mut self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
        margin_pt: Option<f64>,
    ) -> Result<(), WordError> {
        if let Some(margin) = margin_pt {
            if !margin.is_finite() || !(0.0..=72.0).contains(&margin) {
                return Err(WordError("单元格边距超出范围".to_owned()));
            }
        }
        self.mutate_table(table_index, move |table| {
            let cell = table
                .rows
                .get_mut(row_index)
                .and_then(|row| row.cells.get_mut(col_index))
                .ok_or_else(|| WordError("表格单元格不存在".to_owned()))?;
            let formatting = cell.formatting.get_or_insert_with(Default::default);
            formatting.margins = margin_pt.map(|margin| {
                let measurement = docx_parse::TableMeasurement {
                    value: (margin * 20.0).round(),
                    kind: "dxa".to_owned(),
                };
                docx_parse::CellMargins {
                    top: Some(measurement.clone()),
                    bottom: Some(measurement.clone()),
                    left: Some(measurement.clone()),
                    right: Some(measurement),
                    ..Default::default()
                }
            });
            Ok(())
        })
    }

    /// Text direction of one table cell.
    pub fn table_cell_text_direction(
        &self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
    ) -> WordCellTextDirection {
        let mut counter = 0usize;
        let direction = find_table(&self.text.body().content, table_index, &mut counter)
            .and_then(|table| table.rows.get(row_index))
            .and_then(|row| row.cells.get(col_index))
            .and_then(|cell| cell.formatting.as_ref())
            .and_then(|formatting| formatting.text_direction.as_deref());
        match direction {
            Some("tbRl") => WordCellTextDirection::Clockwise,
            Some("btLr") => WordCellTextDirection::CounterClockwise,
            _ => WordCellTextDirection::Horizontal,
        }
    }

    fn table_content_width_twips(&self) -> f64 {
        let setup = self.page_setup();
        let page_width_px = self.page_size(0).0 as f64;
        (page_width_px * 15.0 - setup.margin_left - setup.margin_right).max(1_440.0)
    }

    fn table_column_widths_twips(
        table: &betteroffice_docx::Table,
        columns: usize,
        default_total: f64,
    ) -> Vec<f64> {
        if let Some(widths) = table.column_widths.as_ref() {
            if widths.len() >= columns && widths[..columns].iter().all(|width| *width > 0.0) {
                return widths[..columns].to_vec();
            }
        }
        let mut derived: Vec<Option<f64>> = vec![None; columns];
        if let Some(row) = table.rows.first() {
            let mut column = 0usize;
            for cell in &row.cells {
                let span = cell_grid_span(cell);
                if let Some(width) = cell
                    .formatting
                    .as_ref()
                    .and_then(|formatting| formatting.width.as_ref())
                    .filter(|measure| measure.kind == "dxa" && measure.value > 0.0)
                    .map(|measure| measure.value / span as f64)
                {
                    for offset in 0..span {
                        if let Some(slot) = derived.get_mut(column + offset) {
                            *slot = Some(width);
                        }
                    }
                }
                column += span;
            }
        }
        let total = table
            .formatting
            .as_ref()
            .and_then(|formatting| formatting.width.as_ref())
            .filter(|measure| measure.kind == "dxa" && measure.value > 0.0)
            .map(|measure| measure.value)
            .unwrap_or(default_total);
        let fallback = total / columns as f64;
        derived
            .into_iter()
            .map(|width| width.unwrap_or(fallback))
            .collect()
    }

    fn apply_table_column_widths(
        table: &mut betteroffice_docx::Table,
        widths: &[f64],
    ) -> Result<(), WordError> {
        if widths.is_empty()
            || widths
                .iter()
                .any(|width| !width.is_finite() || *width <= 0.0)
        {
            return Err(WordError("列宽无效".to_owned()));
        }
        let total: f64 = widths.iter().sum();
        table.column_widths = Some(widths.to_vec());
        let formatting = table.formatting.get_or_insert_with(Default::default);
        formatting.width = Some(docx_parse::TableMeasurement {
            value: total.round(),
            kind: "dxa".to_owned(),
        });
        for row in &mut table.rows {
            let mut column = 0usize;
            for cell in &mut row.cells {
                let span = cell_grid_span(cell);
                let mut cell_width = 0.0;
                for offset in 0..span {
                    cell_width += widths
                        .get(column + offset)
                        .copied()
                        .or_else(|| widths.last().copied())
                        .unwrap_or(1_440.0);
                }
                let formatting = cell.formatting.get_or_insert_with(Default::default);
                formatting.width = Some(docx_parse::TableMeasurement {
                    value: cell_width.round(),
                    kind: "dxa".to_owned(),
                });
                column += span;
            }
        }
        Ok(())
    }

    /// Table column widths in points when the table carries width information.
    pub fn table_column_widths(&self, table_index: usize) -> Option<Vec<f64>> {
        let table = self.text.tables().get(table_index).copied()?;
        let columns = table.rows.iter().map(row_grid_columns).max().unwrap_or(0);
        if columns == 0 {
            return None;
        }
        let default_total = self.table_content_width_twips();
        Some(
            Self::table_column_widths_twips(table, columns, default_total)
                .into_iter()
                .map(|width| width / 20.0)
                .collect(),
        )
    }

    /// Total table width in points (explicit width or the sum of columns).
    pub fn table_width(&self, table_index: usize) -> Option<f64> {
        let table = self.text.tables().get(table_index).copied()?;
        if let Some(measure) = table
            .formatting
            .as_ref()
            .and_then(|formatting| formatting.width.as_ref())
        {
            if measure.kind == "dxa" {
                return Some(measure.value / 20.0);
            }
        }
        self.table_column_widths(table_index)
            .map(|widths| widths.into_iter().sum())
    }

    /// Set one table column width in points, updating grid columns, cell widths
    /// and the overall table width.
    pub fn set_table_column_width(
        &mut self,
        table_index: usize,
        column_index: usize,
        width_pt: f64,
    ) -> Result<(), WordError> {
        if !width_pt.is_finite() || !(8.0..=720.0).contains(&width_pt) {
            return Err(WordError("列宽超出范围".to_owned()));
        }
        let default_total = self.table_content_width_twips();
        self.mutate_table(table_index, move |table| {
            let columns = table.rows.iter().map(row_grid_columns).max().unwrap_or(0);
            if column_index >= columns {
                return Err(WordError("表格列不存在".to_owned()));
            }
            let mut widths = Self::table_column_widths_twips(table, columns, default_total);
            widths[column_index] = (width_pt * 20.0).round();
            Self::apply_table_column_widths(table, &widths)
        })
    }

    /// Grow or shrink the grid column containing a table cell by delta points.
    pub fn adjust_table_column_width(
        &mut self,
        table_index: usize,
        row_index: usize,
        cell_index: usize,
        delta_pt: f64,
    ) -> Result<(), WordError> {
        if !delta_pt.is_finite() {
            return Err(WordError("列宽变化无效".to_owned()));
        }
        let default_total = self.table_content_width_twips();
        self.mutate_table(table_index, move |table| {
            let Some(row) = table.rows.get(row_index) else {
                return Err(WordError("表格行不存在".to_owned()));
            };
            if cell_index >= row.cells.len() {
                return Err(WordError("表格单元格不存在".to_owned()));
            }
            let column_index: usize = row.cells.iter().take(cell_index).map(cell_grid_span).sum();
            let columns = table.rows.iter().map(row_grid_columns).max().unwrap_or(0);
            if column_index >= columns {
                return Err(WordError("表格列不存在".to_owned()));
            }
            let mut widths = Self::table_column_widths_twips(table, columns, default_total);
            let current = widths
                .get(column_index)
                .copied()
                .unwrap_or(default_total / columns as f64);
            let next = (current + delta_pt * 20.0).clamp(160.0, 14_400.0);
            widths[column_index] = next.round();
            Self::apply_table_column_widths(table, &widths)
        })
    }

    /// Distribute the table's current total width equally across all columns.
    pub fn distribute_table_columns(&mut self, table_index: usize) -> Result<(), WordError> {
        let default_total = self.table_content_width_twips();
        self.mutate_table(table_index, move |table| {
            let columns = table.rows.iter().map(row_grid_columns).max().unwrap_or(0);
            if columns == 0 {
                return Err(WordError("表格没有列".to_owned()));
            }
            let widths = Self::table_column_widths_twips(table, columns, default_total);
            let total: f64 = widths.iter().sum();
            let each = (total / columns as f64).max(160.0);
            let distributed = vec![each; columns];
            Self::apply_table_column_widths(table, &distributed)
        })
    }

    /// Horizontal alignment of a table (defaults to left).
    pub fn table_alignment(&self, table_index: usize) -> WordTableAlignment {
        let mut counter = 0usize;
        let value = find_table(&self.text.body().content, table_index, &mut counter)
            .and_then(|table| table.formatting.as_ref())
            .and_then(|formatting| formatting.justification.as_deref());
        match value {
            Some("center") => WordTableAlignment::Center,
            Some("right") => WordTableAlignment::Right,
            _ => WordTableAlignment::Left,
        }
    }

    /// Align a table left, center or right within the page margins.
    pub fn set_table_alignment(
        &mut self,
        table_index: usize,
        alignment: WordTableAlignment,
    ) -> Result<(), WordError> {
        let value = match alignment {
            WordTableAlignment::Left => "left",
            WordTableAlignment::Center => "center",
            WordTableAlignment::Right => "right",
        };
        self.mutate_table(table_index, move |table| {
            let formatting = table.formatting.get_or_insert_with(Default::default);
            formatting.justification = Some(value.to_owned());
            Ok(())
        })
    }

    /// Current width algorithm of a table (defaults to autofit).
    pub fn table_layout(&self, table_index: usize) -> WordTableLayout {
        let mut counter = 0usize;
        let value = find_table(&self.text.body().content, table_index, &mut counter)
            .and_then(|table| table.formatting.as_ref())
            .and_then(|formatting| formatting.layout.as_deref());
        if value == Some("fixed") {
            WordTableLayout::Fixed
        } else {
            WordTableLayout::Autofit
        }
    }

    /// Switch a table between autofit and fixed layout.
    pub fn set_table_layout(
        &mut self,
        table_index: usize,
        layout: WordTableLayout,
    ) -> Result<(), WordError> {
        let value = match layout {
            WordTableLayout::Autofit => "autofit",
            WordTableLayout::Fixed => "fixed",
        };
        self.mutate_table(table_index, move |table| {
            let formatting = table.formatting.get_or_insert_with(Default::default);
            formatting.layout = Some(value.to_owned());
            Ok(())
        })
    }

    /// Border preset of one table cell.
    pub fn table_cell_borders(
        &self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
    ) -> WordCellBorder {
        let mut counter = 0usize;
        let borders = find_table(&self.text.body().content, table_index, &mut counter)
            .and_then(|table| table.rows.get(row_index))
            .and_then(|row| row.cells.get(col_index))
            .and_then(|cell| cell.formatting.as_ref())
            .and_then(|formatting| formatting.borders.as_ref());
        match borders {
            Some(borders) if borders.top.is_some() || borders.left.is_some() => WordCellBorder::All,
            Some(borders) if borders.bottom.is_some() => WordCellBorder::Bottom,
            _ => WordCellBorder::None,
        }
    }

    /// Set or clear the border of one table cell.
    pub fn set_table_cell_borders(
        &mut self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
        preset: WordCellBorder,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            let cell = table
                .rows
                .get_mut(row_index)
                .and_then(|row| row.cells.get_mut(col_index))
                .ok_or_else(|| WordError("表格单元格不存在".to_owned()))?;
            let formatting = cell.formatting.get_or_insert_with(Default::default);
            formatting.borders = match preset {
                WordCellBorder::None => None,
                WordCellBorder::All => Some(docx_parse::Borders {
                    top: Some(paragraph_border()),
                    bottom: Some(paragraph_border()),
                    left: Some(paragraph_border()),
                    right: Some(paragraph_border()),
                    ..Default::default()
                }),
                WordCellBorder::Bottom => Some(docx_parse::Borders {
                    bottom: Some(paragraph_border()),
                    ..Default::default()
                }),
            };
            Ok(())
        })
    }

    /// Set the text direction of one table cell.
    pub fn set_table_cell_text_direction(
        &mut self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
        direction: WordCellTextDirection,
    ) -> Result<(), WordError> {
        let value = match direction {
            WordCellTextDirection::Horizontal => None,
            WordCellTextDirection::Clockwise => Some("tbRl"),
            WordCellTextDirection::CounterClockwise => Some("btLr"),
        };
        self.mutate_table(table_index, move |table| {
            let cell = table
                .rows
                .get_mut(row_index)
                .and_then(|row| row.cells.get_mut(col_index))
                .ok_or_else(|| WordError("表格单元格不存在".to_owned()))?;
            let formatting = cell.formatting.get_or_insert_with(Default::default);
            formatting.text_direction = value.map(str::to_owned);
            Ok(())
        })
    }

    /// Delete a table (top-level or nested), preserving the rest of the body.
    pub fn delete_table(&mut self, table_index: usize) -> Result<(), WordError> {
        {
            let model = self.text.model_mut();
            let mut counter = 0usize;
            if !remove_table(&mut model.body.content, table_index, &mut counter) {
                return Err(WordError("表格不存在".to_owned()));
            }
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Delete one row from a table; it keeps at least one row.
    pub fn delete_table_row(
        &mut self,
        table_index: usize,
        row_index: usize,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            if table.rows.len() <= 1 {
                return Err(WordError("表格至少保留一行".to_owned()));
            }
            if row_index >= table.rows.len() {
                return Err(WordError("表格行不存在".to_owned()));
            }
            table.rows.remove(row_index);
            Ok(())
        })
    }

    /// Insert an empty column before or after `col_index` in a table.
    pub fn insert_table_column(
        &mut self,
        table_index: usize,
        col_index: usize,
        before: bool,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            let cols = table
                .rows
                .iter()
                .map(|row| row.cells.len())
                .max()
                .unwrap_or(0);
            if col_index >= cols {
                return Err(WordError("表格列不存在".to_owned()));
            }
            if cols >= 63 {
                return Err(WordError("表格列数超出范围".to_owned()));
            }
            let at = if before { col_index } else { col_index + 1 };
            for row in &mut table.rows {
                let cell = Self::empty_table_cell()?;
                let position = at.min(row.cells.len());
                row.cells.insert(position, cell);
            }
            Ok(())
        })
    }

    /// Delete one column from a table; it keeps at least one column.
    pub fn delete_table_column(
        &mut self,
        table_index: usize,
        col_index: usize,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            let cols = table
                .rows
                .iter()
                .map(|row| row.cells.len())
                .max()
                .unwrap_or(0);
            if cols <= 1 {
                return Err(WordError("表格至少保留一列".to_owned()));
            }
            if col_index >= cols {
                return Err(WordError("表格列不存在".to_owned()));
            }
            for row in &mut table.rows {
                if col_index < row.cells.len() {
                    row.cells.remove(col_index);
                }
            }
            Ok(())
        })
    }

    /// Merge the table cell at (row_index, col_index) with its right neighbour.
    pub fn merge_table_cells_right(
        &mut self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            let Some(row) = table.rows.get_mut(row_index) else {
                return Err(WordError("表格行不存在".to_owned()));
            };
            if col_index + 1 >= row.cells.len() {
                return Err(WordError("右侧没有可合并的单元格".to_owned()));
            }
            let next = row.cells.remove(col_index + 1);
            let span = cell_grid_span(&row.cells[col_index]) + cell_grid_span(&next);
            let next_has_text = cell_has_text(&next);
            let next_content = next.content;
            let current = &mut row.cells[col_index];
            let formatting = current.formatting.get_or_insert_with(Default::default);
            formatting.grid_span = (span > 1).then_some(span as f64);
            if next_has_text {
                current.content.extend(next_content);
            }
            Ok(())
        })
    }

    /// Merge the table cell at (row_index, col_index) with the cell below it.
    pub fn merge_table_cells_down(
        &mut self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            let Some(current) = table
                .rows
                .get(row_index)
                .and_then(|row| row.cells.get(col_index))
            else {
                return Err(WordError("单元格不存在".to_owned()));
            };
            let Some(below) = table
                .rows
                .get(row_index + 1)
                .and_then(|row| row.cells.get(col_index))
            else {
                return Err(WordError("下方没有可合并的单元格".to_owned()));
            };
            if current
                .formatting
                .as_ref()
                .and_then(|formatting| formatting.v_merge.as_deref())
                == Some("restart")
                || below
                    .formatting
                    .as_ref()
                    .and_then(|formatting| formatting.v_merge.as_deref())
                    == Some("continue")
            {
                return Err(WordError("该单元格已纵向合并".to_owned()));
            }
            if cell_grid_span(current) != cell_grid_span(below) {
                return Err(WordError("纵向合并要求列跨度一致".to_owned()));
            }
            let empty_content = Self::empty_table_cell()?.content;
            let (above_rows, below_rows) = table.rows.split_at_mut(row_index + 1);
            let current = &mut above_rows[row_index].cells[col_index];
            let below = &mut below_rows[0].cells[col_index];
            if cell_has_text(below) {
                current.content.append(&mut below.content);
            }
            below.content = empty_content;
            let current_formatting = current.formatting.get_or_insert_with(Default::default);
            current_formatting.v_merge = Some("restart".to_owned());
            let below_formatting = below.formatting.get_or_insert_with(Default::default);
            below_formatting.v_merge = Some("continue".to_owned());
            Ok(())
        })
    }

    /// Split a horizontally or vertically merged table cell back into cells.
    pub fn split_table_cell(
        &mut self,
        table_index: usize,
        row_index: usize,
        col_index: usize,
    ) -> Result<(), WordError> {
        self.mutate_table(table_index, move |table| {
            let Some(cell) = table
                .rows
                .get(row_index)
                .and_then(|row| row.cells.get(col_index))
            else {
                return Err(WordError("单元格不存在".to_owned()));
            };
            let span = cell_grid_span(cell);
            let v_merge = cell
                .formatting
                .as_ref()
                .and_then(|formatting| formatting.v_merge.clone())
                .unwrap_or_default();
            let restart = v_merge == "restart";
            let continuation = v_merge == "continue";
            if span <= 1 && !restart && !continuation {
                return Err(WordError("该单元格不是合并单元格".to_owned()));
            }
            let mut empty_cells = Vec::new();
            for _ in 1..span {
                empty_cells.push(Self::empty_table_cell()?);
            }
            {
                let row = table.rows.get_mut(row_index).expect("row exists");
                if span > 1 {
                    if let Some(formatting) = row.cells[col_index].formatting.as_mut() {
                        formatting.grid_span = None;
                    }
                    for (offset, empty) in empty_cells.into_iter().enumerate() {
                        row.cells.insert(col_index + 1 + offset, empty);
                    }
                }
                if restart || continuation {
                    if let Some(formatting) = row.cells[col_index].formatting.as_mut() {
                        formatting.v_merge = None;
                    }
                }
            }
            if restart {
                for following in table.rows.iter_mut().skip(row_index + 1) {
                    let mut cleared = false;
                    for column in col_index..col_index + span {
                        let Some(cell) = following.cells.get_mut(column) else {
                            continue;
                        };
                        let is_continue = cell
                            .formatting
                            .as_ref()
                            .and_then(|formatting| formatting.v_merge.as_deref())
                            == Some("continue");
                        if is_continue {
                            if let Some(formatting) = cell.formatting.as_mut() {
                                formatting.v_merge = None;
                            }
                            cleared = true;
                        }
                    }
                    if !cleared {
                        break;
                    }
                }
            }
            Ok(())
        })
    }

    /// Delete a paragraph; the body always keeps at least one.
    pub fn delete_paragraph(&mut self, index: usize) -> Result<(), WordError> {
        {
            let model = self.text.model_mut();
            if collected_paragraph_count(&model.body.content) <= 1 {
                return Err(WordError("至少保留一个段落".to_owned()));
            }
            if !remove_paragraph_at(&mut model.body.content, index) {
                return Err(WordError("段落不存在".to_owned()));
            }
        }
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    /// Replace a paragraph's text through the engine, then lay the document out again.
    pub fn set_paragraph_text(&mut self, index: usize, text: &str) -> Result<(), WordError> {
        self.text
            .replace_paragraph_text_at(index, text)
            .map_err(|error| WordError(error.to_string()))?;
        let bytes = self
            .text
            .save()
            .map_err(|error| WordError(error.to_string()))?;
        self.reload(bytes)
    }

    fn replace_document(&mut self, bytes: Vec<u8>) -> Result<(), WordError> {
        self.engine = WordEngine::open(&bytes).map_err(WordError)?;
        self.text = Document::open(&bytes).map_err(|error| WordError(error.to_string()))?;
        self.blocks = build_blocks(&self.text);
        self.tables = self.text.structure().body_tables;
        self.title = self
            .blocks
            .iter()
            .find_map(|block| match block {
                WordBlock::Heading { level: 0, runs } => Some(runs_text(runs).trim().to_owned()),
                _ => None,
            })
            .or_else(|| {
                self.blocks
                    .iter()
                    .map(WordBlock::plain_text)
                    .find(|text| !text.trim().is_empty())
            })
            .unwrap_or_else(|| "Word".to_owned());
        self.source = bytes;
        self.review = WordReview::default();
        self.review_loaded = false;
        Ok(())
    }

    fn reload(&mut self, bytes: Vec<u8>) -> Result<(), WordError> {
        if bytes != self.source {
            if self
                .undo_stack
                .last()
                .is_none_or(|last| last != &self.source)
            {
                self.undo_stack.push(self.source.clone());
                if self.undo_stack.len() > WORD_HISTORY_LIMIT {
                    self.undo_stack.remove(0);
                }
            }
            self.redo_stack.clear();
        }
        self.replace_document(bytes)
    }

    /// Whether there is an earlier edit to restore.
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Whether an undone edit can be reapplied.
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Restore the previous document state. Returns whether anything changed.
    pub fn undo(&mut self) -> Result<bool, WordError> {
        let Some(previous) = self.undo_stack.pop() else {
            return Ok(false);
        };
        self.redo_stack.push(self.source.clone());
        self.replace_document(previous)?;
        Ok(true)
    }

    /// Reapply the last undone edit. Returns whether anything changed.
    pub fn redo(&mut self) -> Result<bool, WordError> {
        let Some(next) = self.redo_stack.pop() else {
            return Ok(false);
        };
        if self
            .undo_stack
            .last()
            .is_none_or(|last| last != &self.source)
        {
            self.undo_stack.push(self.source.clone());
            if self.undo_stack.len() > WORD_HISTORY_LIMIT {
                self.undo_stack.remove(0);
            }
        }
        self.replace_document(next)?;
        Ok(true)
    }

    fn ensure_review(&mut self) {
        if !self.review_loaded {
            self.review = load_review(&self.source);
            self.review_loaded = true;
        }
    }

    /// Comments parsed through BetterOffice's edit session (loaded on demand).
    pub fn comments(&mut self) -> &[WordComment] {
        self.ensure_review();
        &self.review.comments
    }

    /// Pending tracked changes from BetterOffice's edit session (loaded on demand).
    pub fn revisions(&mut self) -> &[WordRevision] {
        self.ensure_review();
        &self.review.revisions
    }

    pub fn review(&self) -> &WordReview {
        &self.review
    }

    pub fn blocks(&self) -> &[WordBlock] {
        &self.blocks
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn plain_text(&self) -> String {
        self.blocks
            .iter()
            .map(WordBlock::plain_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Count words is not meaningful for CJK; expose non-empty block count.
    pub fn block_count(&self) -> usize {
        self.blocks
            .iter()
            .filter(|block| !block.plain_text().is_empty())
            .count()
    }

    pub fn table_count(&self) -> usize {
        self.tables
    }

    /// Pages the engine laid out; known as soon as the document opens.
    pub fn page_count(&self) -> usize {
        self.engine.page_count().max(1)
    }

    /// The page's width over height, for sizing it before it is rendered.
    pub fn page_aspect(&self, page: usize) -> f32 {
        self.engine
            .pages()
            .get(page)
            .filter(|size| size.width > 0.0 && size.height > 0.0)
            .map(|size| size.width / size.height)
            .unwrap_or(DEFAULT_ASPECT)
    }

    /// Rasterize one zero-based page at `scale` (1.0 is 96 dpi).
    pub fn render_page(&self, page: usize, scale: f32) -> Result<(Vec<u8>, u32, u32), WordError> {
        self.engine.render(page, scale).map_err(WordError)
    }
}

/// Number of paragraphs `Document::paragraphs` collects from `blocks`:
/// top-level paragraphs plus those nested in table cells and content controls.
/// Word edit indexes must match this order so they address the same paragraphs
/// the read view (`paragraph_entries`) reports.
fn collected_paragraph_count(blocks: &[betteroffice_docx::BlockContent]) -> usize {
    let mut count = 0;
    for block in blocks {
        match block {
            betteroffice_docx::BlockContent::Paragraph(_) => count += 1,
            betteroffice_docx::BlockContent::Table(table) => {
                for row in &table.rows {
                    for cell in &row.cells {
                        count += collected_paragraph_count(&cell.content);
                    }
                }
            }
            betteroffice_docx::BlockContent::BlockSdt(sdt) => {
                count += collected_paragraph_count(&sdt.content);
            }
            betteroffice_docx::BlockContent::RawXml(_) => {}
        }
    }
    count
}

/// Mutable reference to the `index`-th paragraph in `Document::paragraphs` order.
fn paragraph_mut_at(
    blocks: &mut [betteroffice_docx::BlockContent],
    mut index: usize,
) -> Option<&mut Paragraph> {
    for block in blocks {
        match block {
            betteroffice_docx::BlockContent::Paragraph(paragraph) => {
                if index == 0 {
                    return Some(std::sync::Arc::make_mut(paragraph));
                }
                index -= 1;
            }
            betteroffice_docx::BlockContent::Table(table) => {
                let table = std::sync::Arc::make_mut(table);
                for row in &mut table.rows {
                    for cell in &mut row.cells {
                        let count = collected_paragraph_count(&cell.content);
                        if index < count {
                            return paragraph_mut_at(&mut cell.content, index);
                        }
                        index -= count;
                    }
                }
            }
            betteroffice_docx::BlockContent::BlockSdt(sdt) => {
                let sdt = std::sync::Arc::make_mut(sdt);
                let count = collected_paragraph_count(&sdt.content);
                if index < count {
                    return paragraph_mut_at(&mut sdt.content, index);
                }
                index -= count;
            }
            betteroffice_docx::BlockContent::RawXml(_) => {}
        }
    }
    None
}

/// Remove the `index`-th paragraph in `Document::paragraphs` order,
/// including paragraphs nested in table cells and content controls.
fn remove_paragraph_at(
    blocks: &mut Vec<betteroffice_docx::BlockContent>,
    mut index: usize,
) -> bool {
    let mut position = 0;
    while position < blocks.len() {
        let count = collected_paragraph_count(std::slice::from_ref(&blocks[position]));
        if index < count {
            match &mut blocks[position] {
                betteroffice_docx::BlockContent::Paragraph(_) => {
                    blocks.remove(position);
                    return true;
                }
                betteroffice_docx::BlockContent::Table(table) => {
                    let table = std::sync::Arc::make_mut(table);
                    for row in &mut table.rows {
                        for cell in &mut row.cells {
                            let cell_count = collected_paragraph_count(&cell.content);
                            if index < cell_count {
                                return remove_paragraph_at(&mut cell.content, index);
                            }
                            index -= cell_count;
                        }
                    }
                    return false;
                }
                betteroffice_docx::BlockContent::BlockSdt(sdt) => {
                    let sdt = std::sync::Arc::make_mut(sdt);
                    return remove_paragraph_at(&mut sdt.content, index);
                }
                betteroffice_docx::BlockContent::RawXml(_) => return false,
            }
        }
        index -= count;
        position += 1;
    }
    false
}

fn build_blocks(document: &Document) -> Vec<WordBlock> {
    document
        .paragraphs()
        .into_iter()
        .filter_map(|paragraph| {
            let text = betteroffice_docx::get_paragraph_text(paragraph);
            let text = text.trim_end();
            if text.trim().is_empty() {
                return None;
            }
            let runs = vec![WordRun {
                text: text.to_owned(),
                bold: paragraph_level(paragraph).is_some(),
                italic: false,
                strike: false,
            }];
            Some(match paragraph_level(paragraph) {
                Some(level) => WordBlock::Heading { level, runs },
                None => WordBlock::Paragraph { runs, bullet: None },
            })
        })
        .collect()
}

fn paragraph_level(paragraph: &Paragraph) -> Option<u8> {
    let formatting = paragraph.formatting.as_ref()?;
    if let Some(level) = formatting.style_id.as_deref().and_then(heading_level) {
        return Some(level);
    }
    formatting
        .outline_level
        .map(|level| (level.round().max(0.0) as u8).saturating_add(1).min(9))
}

fn heading_level(style: &str) -> Option<u8> {
    let style = style.trim().to_ascii_lowercase().replace(' ', "");
    if style == "title" {
        return Some(0);
    }
    let level = style
        .strip_prefix("heading")
        .or_else(|| style.strip_prefix("h"))
        .and_then(|rest| rest.parse::<u8>().ok())?;
    (1..=9).contains(&level).then_some(level)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IndentOp {
    FirstLine,
    Hanging,
    Right,
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TabOp {
    Left72,
    Dot144,
    Center216,
    Right288,
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TableOp {
    InsertRowBefore,
    InsertRowAfter,
    DeleteRow,
    InsertColumnBefore,
    InsertColumnAfter,
    DeleteColumn,
    MergeRight,
    MergeDown,
    SplitCell,
    WidenColumn,
    NarrowColumn,
    DistributeColumns,
}

fn remove_comment_anchors(blocks: &mut [betteroffice_docx::BlockContent], comment_id: f64) {
    fn same_id(value: f64, target: f64) -> bool {
        (value - target).abs() < 1e-9
    }
    for block in blocks {
        match block {
            betteroffice_docx::BlockContent::Paragraph(paragraph) => {
                let paragraph = std::sync::Arc::make_mut(paragraph);
                paragraph.content.retain(|content| {
                    !matches!(
                        content,
                        betteroffice_docx::ParagraphContent::CommentRange(marker)
                            if same_id(marker.id, comment_id)
                    )
                });
                for content in &mut paragraph.content {
                    let betteroffice_docx::ParagraphContent::Inline(
                        betteroffice_docx::InlineNode::Run(run),
                    ) = content
                    else {
                        continue;
                    };
                    run.content.retain(|content| {
                        !matches!(
                            content,
                            betteroffice_docx::RunContent::CommentReference {
                                id: Some(id)
                            } if same_id(*id, comment_id)
                        )
                    });
                }
                paragraph.content.retain(|content| {
                    !matches!(
                        content,
                        betteroffice_docx::ParagraphContent::Inline(
                            betteroffice_docx::InlineNode::Run(run)
                        ) if run.content.is_empty()
                    )
                });
            }
            betteroffice_docx::BlockContent::Table(table) => {
                let table = std::sync::Arc::make_mut(table);
                for row in &mut table.rows {
                    for cell in &mut row.cells {
                        remove_comment_anchors(&mut cell.content, comment_id);
                    }
                }
            }
            betteroffice_docx::BlockContent::BlockSdt(sdt) => {
                let sdt = std::sync::Arc::make_mut(sdt);
                remove_comment_anchors(&mut sdt.content, comment_id);
            }
            betteroffice_docx::BlockContent::RawXml(_) => {}
        }
    }
}

enum CommentAction {
    Resolve(bool),
    Delete,
    Edit,
    SaveEdit,
    CancelEdit,
    Reply,
    SendReply,
    CancelReply,
}

/// Table styling actions offered by the ribbon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TableStyleOp {
    ShadeAccent,
    ShadeGray,
    ShadeClear,
    BordersAll,
    BordersOuter,
    BordersNone,
    AlignTop,
    AlignCenter,
    AlignBottom,
    HeaderOn,
    HeaderOff,
    RowHeight24,
    RowHeight36,
    RowHeightExact,
    RowHeightClear,
    CantSplitOn,
    CantSplitOff,
    MarginNarrow,
    MarginNormal,
    MarginWide,
    MarginClear,
    DirectionHorizontal,
    DirectionClockwise,
    DirectionCounterClockwise,
    CellBorderAll,
    CellBorderBottom,
    CellBorderNone,
    TableAlignLeft,
    TableAlignCenter,
    TableAlignRight,
    TableAutofit,
    TableFixed,
}

/// The paragraph being edited, with the text the editor holds.
struct WordEditing {
    index: usize,
    buffer: String,
    focus: bool,
    selection: Option<(usize, usize)>,
}

pub struct WordView {
    document: WordDocument,
    meta: DocumentMeta,
    zoom: f32,
    pages: HashMap<(usize, u32), TextureHandle>,
    /// Insertion order of `pages`, oldest first.
    order: Vec<(usize, u32)>,
    rendered_this_frame: bool,
    render_error: Option<String>,
    editing: Option<WordEditing>,
    dirty: bool,
    selected_paragraph: Option<usize>,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    review_open: bool,
    search: String,
    search_open: bool,
    search_focus: bool,
    search_hits: Vec<usize>,
    search_index: usize,
    scroll_to_page: Option<usize>,
    comment_draft: String,
    comment_edit_id: Option<String>,
    comment_edit_draft: String,
    comment_reply_to: Option<String>,
    comment_reply_draft: String,
    replace_open: bool,
    replace_with: String,
    replace_status: Option<String>,
    hyperlink_open: bool,
    hyperlink_text: String,
    hyperlink_url: String,
    hyperlink_status: Option<String>,
    image_picker: Option<ImagePicker>,
    header_footer_open: bool,
    header_footer_footer: bool,
    header_footer_first: bool,
    header_footer_even: bool,
    header_footer_text: String,
    header_footer_status: Option<String>,
    note_bar_open: bool,
    note_kind: WordNoteKind,
    note_editing_id: Option<u32>,
    note_text: String,
    note_status: Option<String>,
    /// Host owns the document header (file info + copy); hide the viewer's
    /// duplicate stats caption and copy-full-text action.
    host_chrome: bool,
}

impl WordView {
    pub fn new(document: WordDocument) -> Self {
        let title = document.title().to_owned();
        Self {
            document,
            meta: DocumentMeta {
                id: danmo_document_core::DocumentId::new(title.clone()),
                title,
                kind: DocumentKind::Word,
                capabilities: DocumentCapabilities {
                    read: true,
                    edit: true,
                    save: true,
                    save_copy: true,
                    search: false,
                    selection: false,
                    export: true,
                    toc: false,
                },
                save_policy: SavePolicy::Editable,
                load_state: danmo_document_core::LoadState::Ready,
                source_path: None,
                dirty: false,
            },
            zoom: 1.0,
            pages: HashMap::new(),
            order: Vec::new(),
            rendered_this_frame: false,
            render_error: None,
            editing: None,
            dirty: false,
            selected_paragraph: None,
            bold: false,
            italic: false,
            underline: false,
            strike: false,
            review_open: false,
            search: String::new(),
            search_open: false,
            search_focus: false,
            search_hits: Vec::new(),
            search_index: 0,
            scroll_to_page: None,
            comment_draft: String::new(),
            comment_edit_id: None,
            comment_edit_draft: String::new(),
            comment_reply_to: None,
            comment_reply_draft: String::new(),
            replace_open: false,
            replace_with: String::new(),
            replace_status: None,
            hyperlink_open: false,
            hyperlink_text: String::new(),
            hyperlink_url: String::new(),
            hyperlink_status: None,
            image_picker: None,
            header_footer_open: false,
            header_footer_footer: false,
            header_footer_first: false,
            header_footer_even: false,
            header_footer_text: String::new(),
            header_footer_status: None,
            note_bar_open: false,
            note_kind: WordNoteKind::Footnote,
            note_editing_id: None,
            note_text: String::new(),
            note_status: None,
            host_chrome: false,
        }
    }

    /// Let the host supply image bytes for the ribbon's insert-image action.
    pub fn with_image_picker(
        mut self,
        picker: impl Fn() -> Option<WordImageSource> + 'static,
    ) -> Self {
        self.image_picker = Some(Box::new(picker));
        self
    }

    /// The host renders its own document header (file info, mode switch and
    /// copy actions). Hides the viewer's stats caption and copy-full-text
    /// button so the two chrome layers do not duplicate each other.
    pub fn host_chrome(mut self, host_chrome: bool) -> Self {
        self.host_chrome = host_chrome;
        self
    }

    pub fn set_host_chrome(&mut self, host_chrome: bool) {
        self.host_chrome = host_chrome;
    }

    /// Read-only document chrome: pagination, zoom and copy stay available,
    /// while selection/editing and the formatting ribbon are disabled.
    pub fn read_only(mut self) -> Self {
        self.set_read_only(true);
        self
    }

    /// Switch between read-only preview and editable mode (reveals the
    /// formatting ribbon and editing shortcuts when editable).
    pub fn set_read_only(&mut self, read_only: bool) {
        if read_only {
            self.meta.save_policy = SavePolicy::ReadOnly;
            self.meta.capabilities.edit = false;
            self.meta.capabilities.save = false;
            self.meta.capabilities.save_copy = false;
            self.selected_paragraph = None;
            self.editing = None;
        } else {
            self.meta.save_policy = SavePolicy::Editable;
            self.meta.capabilities.edit = true;
            self.meta.capabilities.save = true;
            self.meta.capabilities.save_copy = true;
        }
    }

    pub fn is_read_only(&self) -> bool {
        !self.editable()
    }

    /// Clear the dirty flag after the host has persisted the document.
    pub fn mark_clean(&mut self) {
        self.dirty = false;
        self.meta.dirty = false;
    }

    fn editable(&self) -> bool {
        self.meta.capabilities.edit && self.meta.save_policy.allows_write_back()
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, WordError> {
        Ok(Self::new(WordDocument::from_bytes(bytes)?))
    }

    pub fn document(&self) -> &WordDocument {
        &self.document
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(0.6, 2.0);
    }

    pub fn page_count(&self) -> usize {
        self.document.page_count()
    }

    pub fn review_open(&self) -> bool {
        self.review_open
    }

    pub fn set_review_open(&mut self, open: bool) {
        self.review_open = open;
    }

    pub fn review_comments(&mut self) -> &[WordComment] {
        self.document.comments()
    }

    pub fn review_revisions(&mut self) -> &[WordRevision] {
        self.document.revisions()
    }

    /// Open the search field, including in compact toolbar layouts.
    pub fn open_search(&mut self) {
        self.search_open = true;
        self.search_focus = true;
    }

    pub fn set_search(&mut self, query: impl Into<String>) {
        self.search = query.into();
        self.search_hits = self.document.search_paragraphs(&self.search);
        self.search_index = 0;
        if let Some(index) = self.search_hits.first().copied() {
            self.focus_paragraph(index);
        }
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn search_open(&self) -> bool {
        self.search_open
    }

    pub fn selected_paragraph(&self) -> Option<usize> {
        self.selected_paragraph
    }

    /// Open the paragraph editor for a paragraph index, for host-driven editing.
    pub fn edit_paragraph(&mut self, index: usize) -> bool {
        if !self.editable() {
            return false;
        }
        let Some(text) = self.document.paragraph_text(index) else {
            return false;
        };
        self.selected_paragraph = Some(index);
        self.editing = Some(WordEditing {
            index,
            buffer: text,
            focus: true,
            selection: None,
        });
        if let Some(page) = self.document.page_of_paragraph(index) {
            self.scroll_to_page = Some(page);
        }
        true
    }

    pub fn search_hits(&self) -> usize {
        self.search_hits.len()
    }

    pub fn search_index(&self) -> usize {
        self.search_index
    }

    pub fn next_search_hit(&mut self) {
        if self.search_hits.is_empty() {
            return;
        }
        self.search_index = (self.search_index + 1) % self.search_hits.len();
        self.focus_paragraph(self.search_hits[self.search_index]);
    }

    pub fn prev_search_hit(&mut self) {
        if self.search_hits.is_empty() {
            return;
        }
        self.search_index = if self.search_index == 0 {
            self.search_hits.len() - 1
        } else {
            self.search_index - 1
        };
        self.focus_paragraph(self.search_hits[self.search_index]);
    }

    fn focus_paragraph(&mut self, index: usize) {
        self.selected_paragraph = Some(index);
        if let Some(page) = self.document.page_of_paragraph(index) {
            self.scroll_to_page = Some(page);
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        if self.editable() {
            self.handle_shortcuts(ui);
        }
        self.rendered_this_frame = false;
        let theme = theme(ui.ctx());
        let headings = self.document.headings();
        let mut outline_jump: Option<usize> = None;
        egui::Frame::new()
            .fill(egui::Color32::TRANSPARENT)
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                let compact = ui.available_width() < danmo_ui_core::spec::layout::COMPACT;
                ui.horizontal(|ui| {
                    if IconButton::new(Icon::Minus, "缩小").show(ui).clicked() {
                        self.zoom = (self.zoom - 0.1).max(0.6);
                    }
                    ui.label(
                        RichText::new(format!("{:.0}%", self.zoom * 100.0))
                            .font(theme.font_id(danmo_ui_core::TextRole::MonoSmall))
                            .color(theme.palette.label_secondary),
                    );
                    if IconButton::new(Icon::Plus, "放大").show(ui).clicked() {
                        self.zoom = (self.zoom + 0.1).min(2.0);
                    }
                    ui.separator();
                    if !compact && !self.host_chrome {
                        ui.label(
                            RichText::new(format!(
                                "{} 页 · {} 个段落 · {} 个表格 · {}",
                                self.document.page_count(),
                                self.document.block_count(),
                                self.document.table_count(),
                                if self.editable() {
                                    "可编辑"
                                } else {
                                    "只读"
                                }
                            ))
                            .font(theme.small_font())
                            .color(theme.palette.label_tertiary),
                        );
                    }
                    if compact {
                        let search_visible = self.search_open || !self.search.is_empty();
                        if IconButton::new(Icon::Search, "搜索 Word")
                            .selected(search_visible)
                            .show(ui)
                            .clicked()
                        {
                            if search_visible {
                                self.search_open = false;
                                self.search.clear();
                                self.search_hits.clear();
                                self.search_index = 0;
                            } else {
                                self.open_search();
                            }
                        }
                    }
                    if !compact || self.search_open || !self.search.is_empty() {
                        let mut query = self.search.clone();
                        let search_response = TextInput::new(&mut query)
                            .placeholder("搜索 Word…")
                            .icon(Icon::Search)
                            .width(if compact { 112.0 } else { 150.0 })
                            .show(ui);
                        if self.search_focus {
                            search_response.request_focus();
                            self.search_focus = false;
                        }
                        if search_response.changed() {
                            self.search = query;
                            self.search_hits = self.document.search_paragraphs(&self.search);
                            self.search_index = 0;
                            if let Some(index) = self.search_hits.first().copied() {
                                self.focus_paragraph(index);
                            }
                        }
                    }
                    if !self.search.is_empty() {
                        ui.label(
                            RichText::new(format!(
                                "{}/{}",
                                if self.search_hits.is_empty() {
                                    0
                                } else {
                                    self.search_index + 1
                                },
                                self.search_hits.len()
                            ))
                            .font(theme.small_font())
                            .color(theme.palette.label_tertiary),
                        );
                        if IconButton::new(Icon::ChevronUp, "上一个命中")
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked()
                        {
                            self.prev_search_hit();
                        }
                        if IconButton::new(Icon::ChevronDown, "下一个命中")
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked()
                        {
                            self.next_search_hit();
                        }
                    }
                    if IconButton::new(Icon::Edit, "替换")
                        .size(ControlSize::Small)
                        .selected(self.replace_open)
                        .enabled(self.editable())
                        .show(ui)
                        .clicked()
                    {
                        self.replace_open = !self.replace_open;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !self.host_chrome {
                            let copy = if compact {
                                IconButton::new(Icon::Copy, "复制全文")
                                    .size(ControlSize::Small)
                                    .show(ui)
                            } else {
                                Button::new("复制全文")
                                    .icon(Icon::Copy)
                                    .size(ControlSize::Small)
                                    .show(ui)
                            };
                            if copy.clicked() {
                                ui.ctx().copy_text(self.document.plain_text());
                            }
                            ui.add_space(4.0);
                        }
                        let review = if compact {
                            IconButton::new(Icon::FileText, "批注与修订")
                                .size(ControlSize::Small)
                                .selected(self.review_open)
                                .show(ui)
                        } else {
                            Button::new("批注与修订")
                                .icon(Icon::FileText)
                                .size(ControlSize::Small)
                                .selected(self.review_open)
                                .show(ui)
                        };
                        if review.clicked() {
                            self.review_open = !self.review_open;
                        }
                        ui.add_space(4.0);
                        MenuButton::new("标题大纲")
                            .icon(Icon::List)
                            .icon_only(true)
                            .show(ui, |ui| {
                                if headings.is_empty() {
                                    menu_item(ui, "没有标题", None, None, true);
                                }
                                for heading in &headings {
                                    let indent =
                                        heading.level.unwrap_or(1).saturating_sub(1) as usize;
                                    let mut title = heading.text.trim().replace(['\n', '\r'], " ");
                                    if title.chars().count() > 28 {
                                        title = title.chars().take(27).collect::<String>() + "…";
                                    }
                                    let label = format!("{}{}", "  ".repeat(indent), title);
                                    if menu_item(ui, &label, None, None, false).clicked() {
                                        outline_jump = Some(heading.index);
                                    }
                                }
                            });
                    });
                });
            });
        if let Some(index) = outline_jump {
            self.focus_paragraph(index);
        }
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::Pos2::new(ui.min_rect().left(), ui.cursor().top() - 1.0),
                egui::Vec2::new(ui.available_width(), 1.0),
            ),
            CornerRadius::ZERO,
            theme.palette.border_hairline,
        );
        if self.replace_open && self.editable() {
            self.show_replace_bar(ui);
        }
        if self.hyperlink_open && self.editable() {
            self.show_hyperlink_bar(ui);
        }
        if self.header_footer_open && self.editable() {
            self.show_header_footer_bar(ui);
        }
        if self.note_bar_open && self.editable() {
            self.show_note_bar(ui);
        }
        if self.editable() {
            self.show_ribbon(ui);
        }

        if let Some(error) = &self.render_error {
            egui::Frame::new()
                .fill(theme.palette.bg_page)
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("无法渲染文档：{error}"))
                            .font(theme.font_id(danmo_ui_core::TextRole::Caption))
                            .color(theme.palette.danger),
                    );
                });
            return;
        }

        let scale = (self.zoom * ui.ctx().pixels_per_point()).clamp(0.2, 4.0);
        if self.review_open {
            self.document.ensure_review();
        }
        let total_width = ui.available_width();
        let pane_height = ui.available_height();
        let stack_review = self.review_open && total_width < danmo_ui_core::spec::layout::COMPACT;
        let review_width = 280.0_f32.min((total_width * 0.36).max(200.0));
        let pages_width = if self.review_open && !stack_review {
            (total_width - review_width - 12.0).max(220.0)
        } else {
            total_width
        };
        let pages_height = if stack_review {
            (pane_height * 0.58).max(180.0)
        } else {
            pane_height
        };
        let page_width =
            (theme.spacing.reading_width * self.zoom).min((pages_width - 32.0).max(200.0));
        let mut awaiting_render = false;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(pages_width, pages_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ScrollArea::vertical()
                        .id_salt("danmo-word-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_space(18.0);
                            for page in 0..self.document.page_count() {
                                let height = page_width / self.document.page_aspect(page).max(0.2);
                                ui.horizontal_top(|ui| {
                                    ui.add_space(
                                        ((ui.available_width() - page_width) / 2.0).max(8.0),
                                    );
                                    let (rect, response) = ui.allocate_exact_size(
                                        Vec2::new(page_width, height),
                                        Sense::click(),
                                    );
                                    ui.painter().rect_filled(
                                        rect.expand(1.0),
                                        CornerRadius::same(3),
                                        theme.palette.shadow,
                                    );
                                    ui.painter().rect_filled(
                                        rect,
                                        CornerRadius::same(2),
                                        Color32::WHITE,
                                    );
                                    if !ui.is_rect_visible(rect) {
                                        return;
                                    }
                                    match self.ensure_page(ui.ctx(), page, scale) {
                                        Some(texture) => {
                                            ui.painter().image(
                                                texture.id(),
                                                rect,
                                                egui::Rect::from_min_max(
                                                    egui::Pos2::ZERO,
                                                    egui::Pos2::new(1.0, 1.0),
                                                ),
                                                Color32::WHITE,
                                            );
                                        }
                                        None => {
                                            awaiting_render = true;
                                            ui.painter().text(
                                                rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                format!("正在排版第 {} 页…", page + 1),
                                                theme.font_id(danmo_ui_core::TextRole::Caption),
                                                theme.palette.label_tertiary,
                                            );
                                        }
                                    }
                                    if self.scroll_to_page == Some(page) {
                                        ui.scroll_to_rect(rect, Some(egui::Align::Center));
                                        self.scroll_to_page = None;
                                    }
                                    if self.editable() && response.clicked() {
                                        if let Some(pos) = response.interact_pointer_pos() {
                                            let (page_w, page_h) = self.document.page_size(page);
                                            let x = (pos.x - rect.left()) / rect.width() * page_w;
                                            let y = (pos.y - rect.top()) / rect.height() * page_h;
                                            if let Some(index) =
                                                self.document.paragraph_at(page, x, y)
                                            {
                                                self.selected_paragraph = Some(index);
                                                if let Some(text) =
                                                    self.document.paragraph_text(index)
                                                {
                                                    self.editing = Some(WordEditing {
                                                        index,
                                                        buffer: text,
                                                        focus: true,
                                                        selection: None,
                                                    });
                                                }
                                            }
                                        }
                                    }
                                });
                                ui.add_space(16.0);
                            }
                            ui.add_space(32.0);
                        });
                },
            );
            if self.review_open && !stack_review {
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(review_width, pane_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.show_review(ui),
                );
            }
        });
        if stack_review {
            ui.add_space(8.0);
            self.show_review(ui);
        }

        if self.editable() {
            self.show_editor(ui);
        }

        if awaiting_render || self.rendered_this_frame {
            ui.ctx().request_repaint();
        }
    }

    fn show_replace_bar(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        let mut replace_with = std::mem::take(&mut self.replace_with);
        let status = self.replace_status.clone();
        let can_replace = !self.search.trim().is_empty();
        let mut replace_current = false;
        let mut replace_all = false;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    TextInput::new(&mut replace_with)
                        .placeholder("替换为…")
                        .accessible_name("替换为")
                        .width(200.0)
                        .show(ui);
                    if Button::new("替换当前")
                        .size(ControlSize::Small)
                        .enabled(can_replace)
                        .show(ui)
                        .clicked()
                    {
                        replace_current = true;
                    }
                    if Button::new("全部替换")
                        .size(ControlSize::Small)
                        .enabled(can_replace)
                        .show(ui)
                        .clicked()
                    {
                        replace_all = true;
                    }
                    if let Some(status) = &status {
                        ui.label(
                            RichText::new(status)
                                .font(theme.small_font())
                                .color(theme.palette.label_tertiary),
                        );
                    }
                });
            });
        self.replace_with = replace_with;
        if replace_current || replace_all {
            let query = self.search.clone();
            let replacement = self.replace_with.clone();
            if replace_all {
                match self.document.replace_all(&query, &replacement) {
                    Ok(0) => self.replace_status = Some("未找到匹配".to_owned()),
                    Ok(count) => {
                        self.replace_status = Some(format!("已替换 {count} 处"));
                        self.refresh_after_search_edit();
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            } else {
                let target = self
                    .selected_paragraph
                    .or_else(|| self.search_hits.get(self.search_index).copied());
                let Some(index) = target else {
                    self.replace_status = Some("先搜索并选择一个段落".to_owned());
                    return;
                };
                match self
                    .document
                    .replace_in_paragraph(index, &query, &replacement, false)
                {
                    Ok(0) => self.replace_status = Some("未找到匹配".to_owned()),
                    Ok(count) => {
                        self.replace_status = Some(format!("已替换 {count} 处"));
                        self.refresh_after_search_edit();
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
        }
    }

    fn show_header_footer_bar(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        let footer = self.header_footer_footer;
        let first = self.header_footer_first;
        let even = self.header_footer_even;
        let target = match (first, even, footer) {
            (true, _, true) => "首页页脚",
            (true, _, false) => "首页页眉",
            (_, true, true) => "偶数页页脚",
            (_, true, false) => "偶数页页眉",
            (_, _, true) => "页脚",
            (_, _, false) => "页眉",
        };
        let mut text = std::mem::take(&mut self.header_footer_text);
        let status = self.header_footer_status.clone();
        let mut apply = false;
        let mut close = false;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(target)
                            .font(theme.small_font())
                            .color(theme.palette.label_secondary),
                    );
                    TextInput::new(&mut text)
                        .placeholder(&format!("输入{target}内容…"))
                        .accessible_name(target)
                        .width(340.0)
                        .show(ui);
                    if Button::new("应用")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        apply = true;
                    }
                    if IconButton::new(Icon::Close, "关闭页眉页脚")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        close = true;
                    }
                    if let Some(status) = &status {
                        ui.label(
                            RichText::new(status)
                                .font(theme.small_font())
                                .color(theme.palette.label_tertiary),
                        );
                    }
                });
            });
        self.header_footer_text = text;
        if apply {
            let result = match (first, even, footer) {
                (true, _, true) => self
                    .document
                    .set_first_page_footer_text(self.header_footer_text.as_str()),
                (true, _, false) => self
                    .document
                    .set_first_page_header_text(self.header_footer_text.as_str()),
                (_, true, true) => self
                    .document
                    .set_even_page_footer_text(self.header_footer_text.as_str()),
                (_, true, false) => self
                    .document
                    .set_even_page_header_text(self.header_footer_text.as_str()),
                (_, _, true) => self
                    .document
                    .set_footer_text(self.header_footer_text.as_str()),
                (_, _, false) => self
                    .document
                    .set_header_text(self.header_footer_text.as_str()),
            };
            match result {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                    self.header_footer_status = Some(format!("已更新{target}"));
                }
                Err(error) => self.header_footer_status = Some(error.to_string()),
            }
        }
        if close {
            self.header_footer_open = false;
            self.header_footer_status = None;
        }
    }

    fn show_note_bar(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        let kind = self.note_kind;
        let kind_label = match kind {
            WordNoteKind::Footnote => "脚注",
            WordNoteKind::Endnote => "尾注",
        };
        let notes = self.document.notes(kind);
        let editing_id = self.note_editing_id;
        let mut text = std::mem::take(&mut self.note_text);
        let status = self.note_status.clone();
        let selected = self.selected_paragraph;
        let mut apply = false;
        let mut close = false;
        let mut edit_note: Option<u32> = None;
        let mut delete_note: Option<u32> = None;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let target = match (editing_id, kind) {
                        (Some(id), _) => format!("编辑{kind_label} {id}"),
                        (None, WordNoteKind::Footnote) => "脚注".to_owned(),
                        (None, WordNoteKind::Endnote) => "尾注".to_owned(),
                    };
                    ui.label(
                        RichText::new(target)
                            .font(theme.small_font())
                            .color(theme.palette.label_secondary),
                    );
                    TextInput::new(&mut text)
                        .placeholder(&format!("输入{kind_label}内容…"))
                        .accessible_name(&format!("{kind_label}内容"))
                        .width(300.0)
                        .show(ui);
                    let ready =
                        !text.trim().is_empty() && (editing_id.is_some() || selected.is_some());
                    if Button::new("应用")
                        .size(ControlSize::Small)
                        .enabled(ready)
                        .show(ui)
                        .clicked()
                    {
                        apply = true;
                    }
                    if IconButton::new(Icon::Close, "关闭注释")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        close = true;
                    }
                    if let Some(status) = &status {
                        ui.label(
                            RichText::new(status)
                                .font(theme.small_font())
                                .color(theme.palette.label_tertiary),
                        );
                    }
                });
                if !notes.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for note in &notes {
                            let label = if note.text.chars().count() > 24 {
                                format!(
                                    "{kind_label} {}：{}…",
                                    note.id,
                                    note.text.chars().take(24).collect::<String>()
                                )
                            } else {
                                format!("{kind_label} {}：{}", note.id, note.text)
                            };
                            ui.label(
                                RichText::new(label)
                                    .font(theme.small_font())
                                    .color(theme.palette.label_tertiary),
                            );
                            let edit_label = format!("编辑{kind_label} {}", note.id);
                            if IconButton::new(Icon::Edit, &edit_label)
                                .size(ControlSize::Small)
                                .show(ui)
                                .clicked()
                            {
                                edit_note = Some(note.id);
                            }
                            let delete_label = format!("删除{kind_label} {}", note.id);
                            if IconButton::new(Icon::Trash, &delete_label)
                                .size(ControlSize::Small)
                                .show(ui)
                                .clicked()
                            {
                                delete_note = Some(note.id);
                            }
                        }
                    });
                }
            });
        self.note_text = text;
        if let Some(id) = edit_note {
            if let Some(note) = notes.iter().find(|note| note.id == id) {
                self.note_editing_id = Some(id);
                self.note_text = note.text.clone();
                self.note_status = None;
            }
        }
        if let Some(id) = delete_note {
            match self.document.delete_note(kind, id) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    if self.note_editing_id == Some(id) {
                        self.note_editing_id = None;
                        self.note_text.clear();
                    }
                    self.note_status = Some(format!("已删除{kind_label} {id}"));
                }
                Err(error) => self.note_status = Some(error.to_string()),
            }
        } else if apply {
            let result = if let Some(id) = self.note_editing_id {
                self.document
                    .set_note_text(kind, id, self.note_text.trim())
                    .map(|_| id)
            } else if let Some(index) = self.selected_paragraph {
                match kind {
                    WordNoteKind::Footnote => {
                        self.document.insert_footnote(index, self.note_text.trim())
                    }
                    WordNoteKind::Endnote => {
                        self.document.insert_endnote(index, self.note_text.trim())
                    }
                }
            } else {
                Err(WordError("请先选择段落".to_owned()))
            };
            match result {
                Ok(id) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                    self.note_editing_id = None;
                    self.note_text.clear();
                    self.note_status = Some(format!("已更新{kind_label} {id}"));
                }
                Err(error) => self.note_status = Some(error.to_string()),
            }
        }
        if close {
            self.note_bar_open = false;
            self.note_editing_id = None;
            self.note_text.clear();
            self.note_status = None;
        }
    }

    fn show_hyperlink_bar(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        let mut text = std::mem::take(&mut self.hyperlink_text);
        let mut url = std::mem::take(&mut self.hyperlink_url);
        let status = self.hyperlink_status.clone();
        let selected = self.selected_paragraph;
        let mut insert = false;
        let mut close = false;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    TextInput::new(&mut text)
                        .placeholder("链接文字")
                        .accessible_name("链接文字")
                        .width(140.0)
                        .show(ui);
                    TextInput::new(&mut url)
                        .placeholder("https://…")
                        .accessible_name("链接地址")
                        .width(220.0)
                        .show(ui);
                    let ready =
                        selected.is_some() && !text.trim().is_empty() && !url.trim().is_empty();
                    if Button::new("插入链接")
                        .size(ControlSize::Small)
                        .enabled(ready)
                        .show(ui)
                        .clicked()
                    {
                        insert = true;
                    }
                    if IconButton::new(Icon::Close, "关闭超链接")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        close = true;
                    }
                    if let Some(status) = &status {
                        ui.label(
                            RichText::new(status)
                                .font(theme.small_font())
                                .color(theme.palette.label_tertiary),
                        );
                    }
                });
            });
        self.hyperlink_text = text;
        self.hyperlink_url = url;
        if insert {
            if let Some(index) = selected {
                let text = self.hyperlink_text.clone();
                let url = self.hyperlink_url.clone();
                match self
                    .document
                    .insert_hyperlink_paragraph(index, false, &text, &url)
                {
                    Ok(()) => {
                        self.selected_paragraph = Some(index + 1);
                        self.editing = None;
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                        self.hyperlink_status = Some("已插入链接".to_owned());
                        self.hyperlink_text.clear();
                        self.hyperlink_url.clear();
                        if !self.search.is_empty() {
                            self.search_hits = self.document.search_paragraphs(&self.search);
                        }
                    }
                    Err(error) => self.hyperlink_status = Some(error.to_string()),
                }
            }
        }
        if close {
            self.hyperlink_open = false;
        }
    }

    fn refresh_after_search_edit(&mut self) {
        self.dirty = true;
        self.pages.clear();
        self.order.clear();
        self.render_error = None;
        self.editing = None;
        if !self.search.is_empty() {
            self.search_hits = self.document.search_paragraphs(&self.search);
            if self.search_hits.is_empty() {
                self.search_index = 0;
            } else {
                self.search_index = self.search_index.min(self.search_hits.len() - 1);
                let index = self.search_hits[self.search_index];
                self.focus_paragraph(index);
            }
        }
    }

    fn show_review(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        let review = self.document.review().clone();
        let selected = self.selected_paragraph;
        let editable = self.editable();
        let mut draft = std::mem::take(&mut self.comment_draft);
        let mut edit_draft = std::mem::take(&mut self.comment_edit_draft);
        let mut reply_draft = std::mem::take(&mut self.comment_reply_draft);
        let editing_id = self.comment_edit_id.clone();
        let replying_to = self.comment_reply_to.clone();
        let mut submit_comment = false;
        let mut comment_action: Option<(String, CommentAction)> = None;
        let mut resolve_revision: Option<(String, bool)> = None;
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .stroke(egui::Stroke::new(1.0, theme.palette.border_hairline))
            .corner_radius(CornerRadius::same(theme.radius.control))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("审阅")
                        .font(theme.font_id(danmo_ui_core::TextRole::Nav))
                        .color(theme.palette.label_primary),
                );
                ui.add_space(6.0);
                ScrollArea::vertical()
                    .id_salt("danmo-word-review-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("添加批注")
                                .font(theme.font_id(danmo_ui_core::TextRole::Caption))
                                .color(theme.palette.label_secondary),
                        );
                        if selected.is_some() && editable {
                            TextInput::new(&mut draft)
                                .placeholder("输入批注内容…")
                                .accessible_name("批注内容")
                                .show(ui);
                            let hint = selected
                                .map(|index| format!("附加到第 {} 段", index + 1))
                                .unwrap_or_default();
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(hint)
                                        .font(theme.small_font())
                                        .color(theme.palette.label_quaternary),
                                );
                                if Button::new("添加批注")
                                    .size(ControlSize::Small)
                                    .enabled(!draft.trim().is_empty())
                                    .show(ui)
                                    .clicked()
                                {
                                    submit_comment = true;
                                }
                            });
                        } else if !editable {
                            ui.label(
                                RichText::new("只读文档不能添加批注")
                                    .font(theme.small_font())
                                    .color(theme.palette.label_quaternary),
                            );
                        } else {
                            ui.label(
                                RichText::new("先在页面点击选择段落")
                                    .font(theme.small_font())
                                    .color(theme.palette.label_quaternary),
                            );
                        }
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(format!("批注 ({})", review.comments.len()))
                                .font(theme.font_id(danmo_ui_core::TextRole::Caption))
                                .color(theme.palette.label_secondary),
                        );
                        ui.add_space(4.0);
                        if review.comments.is_empty() {
                            ui.label(
                                RichText::new("没有批注")
                                    .font(theme.small_font())
                                    .color(theme.palette.label_quaternary),
                            );
                        }
                        for comment in &review.comments {
                            egui::Frame::new()
                                .fill(theme.palette.surface_inset)
                                .stroke(egui::Stroke::new(1.0, theme.palette.border_subtle))
                                .corner_radius(CornerRadius::same(theme.radius.button))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    let mut meta = comment.author.clone();
                                    if !comment.date.is_empty() {
                                        if !meta.is_empty() {
                                            meta.push_str(" · ");
                                        }
                                        meta.push_str(&comment.date);
                                    }
                                    if comment.done {
                                        meta.push_str(" · 已解决");
                                    }
                                    if comment.parent_id.is_some() {
                                        meta.push_str(" · 回复");
                                    }
                                    if !meta.is_empty() {
                                        ui.label(
                                            RichText::new(meta)
                                                .font(theme.small_font())
                                                .color(theme.palette.label_tertiary),
                                        );
                                    }
                                    let text = if comment.text.is_empty() {
                                        "（无正文）"
                                    } else {
                                        comment.text.as_str()
                                    };
                                    ui.label(
                                        RichText::new(text)
                                            .font(theme.font_id(danmo_ui_core::TextRole::Caption))
                                            .color(theme.palette.label_secondary),
                                    );
                                    ui.add_space(4.0);
                                    if editable
                                        && editing_id.as_deref() == Some(comment.id.as_str())
                                    {
                                        TextInput::new(&mut edit_draft)
                                            .placeholder("编辑批注内容…")
                                            .accessible_name("编辑批注内容")
                                            .show(ui);
                                        ui.horizontal(|ui| {
                                            if IconButton::new(Icon::Check, "保存批注修改")
                                                .size(ControlSize::Small)
                                                .show(ui)
                                                .clicked()
                                            {
                                                comment_action = Some((
                                                    comment.id.clone(),
                                                    CommentAction::SaveEdit,
                                                ));
                                            }
                                            if IconButton::new(Icon::Close, "取消编辑批注")
                                                .size(ControlSize::Small)
                                                .show(ui)
                                                .clicked()
                                            {
                                                comment_action = Some((
                                                    comment.id.clone(),
                                                    CommentAction::CancelEdit,
                                                ));
                                            }
                                        });
                                    } else if editable
                                        && replying_to.as_deref() == Some(comment.id.as_str())
                                    {
                                        TextInput::new(&mut reply_draft)
                                            .placeholder("输入回复…")
                                            .accessible_name("回复内容")
                                            .show(ui);
                                        ui.horizontal(|ui| {
                                            if IconButton::new(Icon::Check, "发送回复")
                                                .size(ControlSize::Small)
                                                .show(ui)
                                                .clicked()
                                            {
                                                comment_action = Some((
                                                    comment.id.clone(),
                                                    CommentAction::SendReply,
                                                ));
                                            }
                                            if IconButton::new(Icon::Close, "取消回复")
                                                .size(ControlSize::Small)
                                                .show(ui)
                                                .clicked()
                                            {
                                                comment_action = Some((
                                                    comment.id.clone(),
                                                    CommentAction::CancelReply,
                                                ));
                                            }
                                        });
                                    } else {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            let toggle_label = if comment.done {
                                                "重新打开"
                                            } else {
                                                "标记已解决"
                                            };
                                            let toggle_icon = if comment.done {
                                                Icon::Refresh
                                            } else {
                                                Icon::Check
                                            };
                                            if IconButton::new(toggle_icon, toggle_label)
                                                .size(ControlSize::Small)
                                                .enabled(editable)
                                                .show(ui)
                                                .clicked()
                                            {
                                                comment_action = Some((
                                                    comment.id.clone(),
                                                    CommentAction::Resolve(!comment.done),
                                                ));
                                            }
                                            if IconButton::new(Icon::Send, "回复批注")
                                                .size(ControlSize::Small)
                                                .enabled(editable)
                                                .show(ui)
                                                .clicked()
                                            {
                                                comment_action = Some((
                                                    comment.id.clone(),
                                                    CommentAction::Reply,
                                                ));
                                            }
                                            if IconButton::new(Icon::Edit, "编辑批注")
                                                .size(ControlSize::Small)
                                                .enabled(editable)
                                                .show(ui)
                                                .clicked()
                                            {
                                                comment_action =
                                                    Some((comment.id.clone(), CommentAction::Edit));
                                            }
                                            if IconButton::new(Icon::Trash, "删除批注")
                                                .size(ControlSize::Small)
                                                .enabled(editable)
                                                .show(ui)
                                                .clicked()
                                            {
                                                comment_action = Some((
                                                    comment.id.clone(),
                                                    CommentAction::Delete,
                                                ));
                                            }
                                        });
                                    }
                                });
                            ui.add_space(6.0);
                        }
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!("修订 ({})", review.revisions.len()))
                                .font(theme.font_id(danmo_ui_core::TextRole::Caption))
                                .color(theme.palette.label_secondary),
                        );
                        ui.add_space(4.0);
                        if review.revisions.is_empty() {
                            ui.label(
                                RichText::new("没有修订")
                                    .font(theme.small_font())
                                    .color(theme.palette.label_quaternary),
                            );
                        }
                        for revision in &review.revisions {
                            egui::Frame::new()
                                .fill(theme.palette.surface_inset)
                                .stroke(egui::Stroke::new(1.0, theme.palette.border_subtle))
                                .corner_radius(CornerRadius::same(theme.radius.button))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    let mut meta = revision_kind_label(&revision.kind).to_owned();
                                    if !revision.author.is_empty() {
                                        meta.push_str(" · ");
                                        meta.push_str(&revision.author);
                                    }
                                    ui.label(
                                        RichText::new(meta)
                                            .font(theme.small_font())
                                            .color(theme.palette.label_tertiary),
                                    );
                                    if !revision.preview.is_empty() {
                                        ui.label(
                                            RichText::new(&revision.preview)
                                                .font(
                                                    theme.font_id(danmo_ui_core::TextRole::Caption),
                                                )
                                                .color(theme.palette.label_secondary),
                                        );
                                    }
                                    ui.horizontal(|ui| {
                                        if Button::new("接受")
                                            .size(ControlSize::Small)
                                            .show(ui)
                                            .clicked()
                                        {
                                            resolve_revision = Some((revision.id.clone(), true));
                                        }
                                        if Button::new("拒绝")
                                            .size(ControlSize::Small)
                                            .show(ui)
                                            .clicked()
                                        {
                                            resolve_revision = Some((revision.id.clone(), false));
                                        }
                                    });
                                });
                            ui.add_space(6.0);
                        }
                    });
            });
        if let Some((revision_id, accept)) = resolve_revision {
            if editable {
                match self.document.resolve_revision(&revision_id, accept) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
        }
        if let Some((comment_id, action)) = comment_action {
            if editable {
                let result = match action {
                    CommentAction::Resolve(resolved) => {
                        self.document.set_comment_resolved(&comment_id, resolved)
                    }
                    CommentAction::Delete => self.document.delete_comment(&comment_id),
                    CommentAction::Edit => {
                        self.comment_edit_id = Some(comment_id.clone());
                        edit_draft = review
                            .comments
                            .iter()
                            .find(|comment| comment.id == comment_id)
                            .map(|comment| comment.text.clone())
                            .unwrap_or_default();
                        self.comment_reply_to = None;
                        reply_draft.clear();
                        Ok(())
                    }
                    CommentAction::CancelEdit => {
                        self.comment_edit_id = None;
                        edit_draft.clear();
                        Ok(())
                    }
                    CommentAction::Reply => {
                        self.comment_reply_to = Some(comment_id.clone());
                        reply_draft.clear();
                        self.comment_edit_id = None;
                        edit_draft.clear();
                        Ok(())
                    }
                    CommentAction::CancelReply => {
                        self.comment_reply_to = None;
                        reply_draft.clear();
                        Ok(())
                    }
                    CommentAction::SaveEdit => {
                        let result = self.document.edit_comment(&comment_id, edit_draft.trim());
                        if result.is_ok() {
                            self.comment_edit_id = None;
                            edit_draft.clear();
                        }
                        result
                    }
                    CommentAction::SendReply => {
                        let result = self.document.reply_to_comment(
                            &comment_id,
                            reply_draft.trim(),
                            "Danmo",
                        );
                        if result.is_ok() {
                            self.comment_reply_to = None;
                            reply_draft.clear();
                        }
                        result.map(|_| ())
                    }
                };
                match result {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
        }
        if submit_comment && editable {
            if let Some(index) = selected {
                match self.document.add_comment(index, draft.trim(), "Danmo") {
                    Ok(_) => {
                        draft.clear();
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
        }
        self.comment_draft = draft;
        self.comment_edit_draft = edit_draft;
        self.comment_reply_draft = reply_draft;
    }

    /// Restore a history step and drop stale selections / textures.
    fn apply_history(&mut self, undo: bool) {
        let result = if undo {
            self.document.undo()
        } else {
            self.document.redo()
        };
        match result {
            Ok(true) => {
                self.editing = None;
                self.dirty = true;
                self.pages.clear();
                self.order.clear();
                self.render_error = None;
                let count = self.document.block_count();
                self.selected_paragraph = self
                    .selected_paragraph
                    .map(|index| index.min(count.saturating_sub(1)));
            }
            Ok(false) => {}
            Err(error) => self.render_error = Some(error.to_string()),
        }
    }

    /// Common shortcuts: undo/redo, bold, italic, underline and copy on the
    /// selected paragraph.
    fn handle_shortcuts(&mut self, ui: &mut egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (undo, redo, bold, italic, underline, copy) = ui.input(|input| {
            let command = input.modifiers.command;
            let shift = input.modifiers.shift;
            (
                command && !shift && input.key_pressed(egui::Key::Z),
                command && shift && input.key_pressed(egui::Key::Z),
                command && input.key_pressed(egui::Key::B),
                command && input.key_pressed(egui::Key::I),
                command && input.key_pressed(egui::Key::U),
                command && input.key_pressed(egui::Key::C),
            )
        });
        if undo || redo {
            self.apply_history(undo);
            return;
        }
        let Some(index) = self.selected_paragraph else {
            return;
        };
        if copy {
            if let Some(text) = self.document.paragraph_text(index) {
                ui.ctx().copy_text(text);
            }
            return;
        }
        if bold || italic {
            let (next_bold, next_italic) = (
                if bold { Some(!self.bold) } else { None },
                if italic { Some(!self.italic) } else { None },
            );
            if bold {
                self.bold = !self.bold;
            }
            if italic {
                self.italic = !self.italic;
            }
            match self
                .document
                .format_paragraph(index, next_bold, next_italic, None)
            {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if underline {
            self.underline = !self.underline;
            match self.document.set_paragraph_underline(index, self.underline) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
    }

    /// The formatting ribbon, in the native viewer's groups.
    fn show_ribbon(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let mut bold = None;
        let mut italic = None;
        let mut underline = None;
        let mut strike = None;
        let mut font_size = None;
        let mut font_family: Option<Option<String>> = None;
        let mut character_spacing: Option<Option<f64>> = None;
        let mut text_color = None;
        let mut alignment = None;
        let mut style: Option<String> = None;
        let mut caps_choice: Option<WordCaps> = None;
        let mut hidden_choice: Option<bool> = None;
        let mut insert: Option<(bool, String)> = None;
        let mut insert_table: Option<(usize, usize)> = None;
        let mut table_op: Option<TableOp> = None;
        let mut table_style: Option<TableStyleOp> = None;
        let mut delete_table: Option<usize> = None;
        let mut delete = false;
        let mut undo_requested = false;
        let mut redo_requested = false;
        let mut line_spacing: Option<f64> = None;
        let mut paragraph_spacing: Option<(f64, f64)> = None;
        let mut indent_delta: Option<f64> = None;
        let mut indent_op: Option<IndentOp> = None;
        let mut tab_op: Option<TabOp> = None;
        let mut keep_with_next_choice: Option<bool> = None;
        let mut keep_lines_choice: Option<bool> = None;
        let mut widow_choice: Option<bool> = None;
        let mut move_paragraph: Option<bool> = None;
        let mut page_break_before: Option<bool> = None;
        let mut paragraph_list: Option<Option<WordListKind>> = None;
        let mut paragraph_bidi: Option<bool> = None;
        let mut list_level: Option<bool> = None;
        let mut toggle_hyperlink = false;
        let mut insert_image = false;
        let mut page_orientation: Option<bool> = None;
        let mut page_margin: Option<f64> = None;
        let mut page_size: Option<WordPaperSize> = None;
        let mut header_footer_choice: Option<(bool, bool, bool)> = None;
        let mut note_choice: Option<WordNoteKind> = None;
        let mut disable_title_page = false;
        let mut disable_even_odd = false;
        let mut watermark_choice: Option<String> = None;
        let mut column_choice: Option<u8> = None;
        let mut column_spacing: Option<f64> = None;
        let mut column_separator: Option<bool> = None;
        let mut highlight: Option<Option<String>> = None;
        let mut baseline: Option<WordBaseline> = None;
        let mut paragraph_shading_choice: Option<Option<String>> = None;
        let mut paragraph_border_choice: Option<WordParagraphBorder> = None;
        let mut page_border_choice: Option<WordPageBorder> = None;
        let mut page_number_choice: Option<Option<WordPageNumber>> = None;
        let mut page_number_format_choice: Option<WordPageNumberFormat> = None;
        let mut page_number_start_choice: Option<Option<u32>> = None;
        let mut vertical_align_choice: Option<WordSectionVerticalAlignment> = None;
        let selected = self.selected_paragraph;
        let keep_with_next_on = selected
            .map(|index| self.document.paragraph_keep_with_next(index))
            .unwrap_or(false);
        let keep_lines_on = selected
            .map(|index| self.document.paragraph_keep_lines_together(index))
            .unwrap_or(false);
        let widow_on = selected
            .map(|index| self.document.paragraph_widow_control(index))
            .unwrap_or(true);
        let column_separator_on = self.document.section_column_separator();
        let selected_cell = selected.and_then(|index| self.document.table_cell_of_paragraph(index));
        let active_range = selected.and_then(|index| {
            self.editing.as_ref().and_then(|editing| {
                if editing.index != index {
                    return None;
                }
                let unchanged =
                    self.document.paragraph_text(index).as_deref() == Some(editing.buffer.as_str());
                if !unchanged {
                    return None;
                }
                editing.selection
            })
        });
        ribbon_bar(ui, |ui| {
            ribbon_group(ui, "历史", |ui| {
                if ribbon_action(ui, Icon::Undo, "撤销", self.document.can_undo()) {
                    undo_requested = true;
                }
                if ribbon_action(ui, Icon::Redo, "恢复", self.document.can_redo()) {
                    redo_requested = true;
                }
            });
            ribbon_divider(ui);
            ribbon_group(ui, "字体", |ui| {
                let enabled = selected.is_some();
                if ribbon_toggle_enabled(ui, Icon::Bold, "加粗", self.bold, enabled) {
                    bold = Some(!self.bold);
                }
                if ribbon_toggle_enabled(ui, Icon::Italic, "倾斜", self.italic, enabled) {
                    italic = Some(!self.italic);
                }
                if ribbon_toggle_enabled(ui, Icon::Underline, "下划线", self.underline, enabled)
                {
                    underline = Some(!self.underline);
                }
                if ribbon_toggle_enabled(ui, Icon::Strikethrough, "删除线", self.strike, enabled)
                {
                    strike = Some(!self.strike);
                }
                MenuButton::new("字体与字号")
                    .icon(Icon::TextBox)
                    .icon_only(true)
                    .enabled(enabled)
                    .show(ui, |ui| {
                        for (label, family) in [
                            ("默认字体", None),
                            ("Calibri", Some("Calibri")),
                            ("Arial", Some("Arial")),
                            ("Times New Roman", Some("Times New Roman")),
                            ("微软雅黑", Some("Microsoft YaHei")),
                            ("宋体", Some("SimSun")),
                            ("等宽", Some("Courier New")),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                font_family = Some(family.map(str::to_owned));
                            }
                        }
                        ui.separator();
                        for (label, spacing) in [
                            ("紧缩字符间距", Some(-0.5)),
                            ("加宽 0.5 pt", Some(0.5)),
                            ("加宽 1 pt", Some(1.0)),
                            ("加宽 2 pt", Some(2.0)),
                            ("清除字符间距", None),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                character_spacing = Some(spacing);
                            }
                        }
                        ui.separator();
                        for size in [10.0, 11.0, 12.0, 14.0, 18.0, 24.0] {
                            if menu_item(ui, &format!("{size:.0} pt"), None, None, !enabled)
                                .clicked()
                                && enabled
                            {
                                font_size = Some(size);
                            }
                        }
                    });
                MenuButton::new("文字颜色")
                    .icon(Icon::FontColor)
                    .icon_only(true)
                    .enabled(enabled)
                    .show(ui, |ui| {
                        for (label, color) in [
                            ("主要文字", color_hex(theme.palette.label_primary)),
                            ("强调色", color_hex(theme.palette.accent)),
                            ("危险色", color_hex(theme.palette.danger)),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                text_color = Some(color);
                            }
                        }
                    });
                MenuButton::new("高亮颜色")
                    .icon(Icon::Palette)
                    .icon_only(true)
                    .enabled(enabled)
                    .show(ui, |ui| {
                        for (label, color) in [
                            ("浅黄", color_hex(theme.palette.warning_surface)),
                            ("浅绿", color_hex(theme.palette.success_surface)),
                            ("浅蓝", color_hex(theme.palette.accent_tint)),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                highlight = Some(Some(color));
                            }
                        }
                        ui.separator();
                        if menu_item(ui, "清除高亮", None, None, !enabled).clicked() && enabled
                        {
                            highlight = Some(None);
                        }
                    });
                MenuButton::new("上下标")
                    .icon(Icon::TextBox)
                    .icon_only(true)
                    .enabled(enabled)
                    .show(ui, |ui| {
                        for (label, value) in [
                            ("上标", WordBaseline::Superscript),
                            ("下标", WordBaseline::Subscript),
                            ("正常文本", WordBaseline::Normal),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                baseline = Some(value);
                            }
                        }
                        ui.separator();
                        for (label, value) in [
                            ("小型大写字母", WordCaps::SmallCaps),
                            ("全部大写", WordCaps::AllCaps),
                            ("正常大小写", WordCaps::Normal),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                caps_choice = Some(value);
                            }
                        }
                        ui.separator();
                        if menu_item(ui, "隐藏文字", None, None, !enabled).clicked() && enabled
                        {
                            hidden_choice = Some(true);
                        }
                        if menu_item(ui, "显示隐藏文字", None, None, !enabled).clicked() && enabled
                        {
                            hidden_choice = Some(false);
                        }
                    });
            });
            ribbon_divider(ui);
            ribbon_group(ui, "文本", |ui| {
                let enabled = selected.is_some();
                for (icon, label, value) in [
                    (Icon::AlignLeft, "左对齐", "left"),
                    (Icon::AlignCenter, "居中", "center"),
                    (Icon::AlignRight, "右对齐", "right"),
                ] {
                    if enabled && ribbon_action(ui, icon, label, true) {
                        alignment = Some(value);
                    } else if !enabled {
                        ribbon_action(ui, icon, label, false);
                    }
                }
            });
            ribbon_divider(ui);
            ribbon_group(ui, "样式", |ui| {
                let mut styles = vec![
                    ("Normal".to_owned(), "正文".to_owned()),
                    ("Heading1".to_owned(), "标题 1".to_owned()),
                    ("Heading2".to_owned(), "标题 2".to_owned()),
                    ("Heading3".to_owned(), "标题 3".to_owned()),
                ];
                for defined in self.document.paragraph_styles() {
                    if styles.iter().any(|(id, _)| id == &defined.id) {
                        continue;
                    }
                    let label = match defined.id.as_str() {
                        "Title" => "文档标题".to_owned(),
                        "Subtitle" => "副标题".to_owned(),
                        "Quote" => "引用".to_owned(),
                        "IntenseQuote" => "强调引用".to_owned(),
                        _ => defined.name,
                    };
                    styles.push((defined.id, label));
                }
                MenuButton::new("段落样式")
                    .icon(Icon::List)
                    .icon_only(true)
                    .show(ui, |ui| {
                        for (value, label) in &styles {
                            if menu_item(ui, label, None, None, false).clicked() {
                                style = Some(value.clone());
                            }
                        }
                    });
            });
            ribbon_divider(ui);
            ribbon_group(ui, "段落", |ui| {
                MenuButton::new("段落操作")
                    .icon(Icon::Plus)
                    .icon_only(true)
                    .show(ui, |ui| {
                        if menu_item(ui, "在上方插入段落", None, None, false).clicked() {
                            insert = Some((true, String::new()));
                        }
                        if menu_item(ui, "在下方插入段落", None, None, false).clicked() {
                            insert = Some((false, String::new()));
                        }
                        if menu_item(ui, "删除段落", None, None, false).clicked() {
                            delete = true;
                        }
                        ui.separator();
                        if menu_item(ui, "插入脚注", None, None, false).clicked() {
                            note_choice = Some(WordNoteKind::Footnote);
                        }
                        if menu_item(ui, "插入尾注", None, None, false).clicked() {
                            note_choice = Some(WordNoteKind::Endnote);
                        }
                        ui.separator();
                        if menu_item(ui, "上移段落", None, None, false).clicked() {
                            move_paragraph = Some(true);
                        }
                        if menu_item(ui, "下移段落", None, None, false).clicked() {
                            move_paragraph = Some(false);
                        }
                        ui.separator();
                        if menu_item(ui, "段前分页", None, None, false).clicked() {
                            page_break_before = Some(true);
                        }
                        if menu_item(ui, "取消段前分页", None, None, false).clicked() {
                            page_break_before = Some(false);
                        }
                        ui.separator();
                        if menu_item(ui, "项目符号列表", None, None, false).clicked() {
                            paragraph_list = Some(Some(WordListKind::Bullet));
                        }
                        if menu_item(ui, "编号列表", None, None, false).clicked() {
                            paragraph_list = Some(Some(WordListKind::Numbered));
                        }
                        if menu_item(ui, "取消列表", None, None, false).clicked() {
                            paragraph_list = Some(None);
                        }
                        if menu_item(ui, "增加列表级别", None, None, false).clicked() {
                            list_level = Some(true);
                        }
                        if menu_item(ui, "降低列表级别", None, None, false).clicked() {
                            list_level = Some(false);
                        }
                        ui.separator();
                        if menu_item(ui, "从右到左排版", None, None, false).clicked() {
                            paragraph_bidi = Some(true);
                        }
                        if menu_item(ui, "恢复从左到右", None, None, false).clicked() {
                            paragraph_bidi = Some(false);
                        }
                        ui.separator();
                        if menu_item(ui, "两端对齐", None, None, false).clicked() {
                            alignment = Some("both");
                        }
                        if menu_item(ui, "分散对齐", None, None, false).clicked() {
                            alignment = Some("distribute");
                        }
                    });
                MenuButton::new("行距")
                    .icon(Icon::List)
                    .icon_only(true)
                    .show(ui, |ui| {
                        for (label, multiplier) in [
                            ("单倍行距", 1.0),
                            ("1.15 倍行距", 1.15),
                            ("1.5 倍行距", 1.5),
                            ("双倍行距", 2.0),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                line_spacing = Some(multiplier);
                            }
                        }
                    });
                MenuButton::new("段间距")
                    .icon(Icon::MoreHorizontal)
                    .icon_only(true)
                    .show(ui, |ui| {
                        for (label, before, after) in [
                            ("无段间距", 0.0, 0.0),
                            ("紧凑", 6.0, 6.0),
                            ("宽松", 12.0, 12.0),
                            ("大间距", 18.0, 18.0),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                paragraph_spacing = Some((before, after));
                            }
                        }
                        ui.separator();
                        let keep_next_label = if keep_with_next_on {
                            "取消与下段同页"
                        } else {
                            "与下段同页"
                        };
                        if menu_item(ui, keep_next_label, None, None, false).clicked() {
                            keep_with_next_choice = Some(!keep_with_next_on);
                        }
                        let keep_lines_label = if keep_lines_on {
                            "取消段中不分页"
                        } else {
                            "段中不分页"
                        };
                        if menu_item(ui, keep_lines_label, None, None, false).clicked() {
                            keep_lines_choice = Some(!keep_lines_on);
                        }
                        let widow_label = if widow_on {
                            "取消孤行控制"
                        } else {
                            "启用孤行控制"
                        };
                        if menu_item(ui, widow_label, None, None, false).clicked() {
                            widow_choice = Some(!widow_on);
                        }
                    });
                MenuButton::new("缩进")
                    .icon(Icon::AlignRight)
                    .icon_only(true)
                    .show(ui, |ui| {
                        if menu_item(ui, "增加缩进", None, None, false).clicked() {
                            indent_delta = Some(24.0);
                        }
                        if menu_item(ui, "减少缩进", None, None, false).clicked() {
                            indent_delta = Some(-24.0);
                        }
                        ui.separator();
                        for (label, op) in [
                            ("首行缩进 24 pt", IndentOp::FirstLine),
                            ("悬挂缩进 24 pt", IndentOp::Hanging),
                            ("右缩进 24 pt", IndentOp::Right),
                            ("清除段落缩进", IndentOp::Clear),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                indent_op = Some(op);
                            }
                        }
                        ui.separator();
                        for (label, op) in [
                            ("制表位 72 pt", TabOp::Left72),
                            ("点线制表位 144 pt", TabOp::Dot144),
                            ("居中制表位 216 pt", TabOp::Center216),
                            ("右对齐制表位 288 pt", TabOp::Right288),
                            ("清除制表位", TabOp::Clear),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                tab_op = Some(op);
                            }
                        }
                    });
                MenuButton::new("段落底纹")
                    .icon(Icon::Palette)
                    .icon_only(true)
                    .show(ui, |ui| {
                        for (label, color) in [
                            ("浅强调", color_hex(theme.palette.accent_tint)),
                            ("浅灰", color_hex(theme.palette.fill_secondary)),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                paragraph_shading_choice = Some(Some(color));
                            }
                        }
                        ui.separator();
                        if menu_item(ui, "清除底纹", None, None, false).clicked() {
                            paragraph_shading_choice = Some(None);
                        }
                    });
                MenuButton::new("段落边框")
                    .icon(Icon::Square)
                    .icon_only(true)
                    .show(ui, |ui| {
                        for (label, preset) in [
                            ("方框", WordParagraphBorder::Box),
                            ("下边框", WordParagraphBorder::Bottom),
                            ("无边框", WordParagraphBorder::None),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                paragraph_border_choice = Some(preset);
                            }
                        }
                    });
            });
            ribbon_divider(ui);
            ribbon_group(ui, "插入", |ui| {
                if ribbon_action(
                    ui,
                    Icon::Image,
                    "图片",
                    selected.is_some() && self.image_picker.is_some(),
                ) && selected.is_some()
                    && self.image_picker.is_some()
                {
                    insert_image = true;
                }
                if ribbon_action(ui, Icon::Link, "超链接", selected.is_some()) {
                    toggle_hyperlink = true;
                }
                MenuButton::new("表格")
                    .icon(Icon::Grid)
                    .icon_only(true)
                    .show(ui, |ui| {
                        for (label, rows, cols) in [
                            ("2 × 2 表格", 2usize, 2usize),
                            ("3 × 3 表格", 3, 3),
                            ("4 × 4 表格", 4, 4),
                        ] {
                            if menu_item(ui, label, None, None, selected.is_none()).clicked()
                                && selected.is_some()
                            {
                                insert_table = Some((rows, cols));
                            }
                        }
                    });
            });
            ribbon_divider(ui);
            ribbon_group(ui, "页面", |ui| {
                MenuButton::new("页面设置")
                    .icon(Icon::File)
                    .icon_only(true)
                    .show(ui, |ui| {
                        if menu_item(ui, "纵向", None, None, false).clicked() {
                            page_orientation = Some(false);
                        }
                        if menu_item(ui, "横向", None, None, false).clicked() {
                            page_orientation = Some(true);
                        }
                        ui.separator();
                        for (label, margin) in [
                            ("窄边距", 720.0),
                            ("常规边距", 1_440.0),
                            ("宽边距", 2_160.0),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                page_margin = Some(margin);
                            }
                        }
                        ui.separator();
                        for size in [
                            WordPaperSize::A4,
                            WordPaperSize::A3,
                            WordPaperSize::A5,
                            WordPaperSize::Letter,
                            WordPaperSize::Legal,
                        ] {
                            if menu_item(ui, size.label(), None, None, false).clicked() {
                                page_size = Some(size);
                            }
                        }
                        ui.separator();
                        for (label, alignment) in [
                            ("页面顶端对齐", WordSectionVerticalAlignment::Top),
                            ("页面垂直居中", WordSectionVerticalAlignment::Center),
                            ("页面底端对齐", WordSectionVerticalAlignment::Bottom),
                            ("页面两端对齐", WordSectionVerticalAlignment::Both),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                vertical_align_choice = Some(alignment);
                            }
                        }
                    });
                MenuButton::new("页眉页脚")
                    .icon(Icon::FileText)
                    .icon_only(true)
                    .show(ui, |ui| {
                        if menu_item(ui, "编辑页眉", None, None, false).clicked() {
                            header_footer_choice = Some((false, false, false));
                        }
                        if menu_item(ui, "编辑页脚", None, None, false).clicked() {
                            header_footer_choice = Some((true, false, false));
                        }
                        ui.separator();
                        if menu_item(ui, "编辑首页页眉", None, None, false).clicked() {
                            header_footer_choice = Some((false, true, false));
                        }
                        if menu_item(ui, "编辑首页页脚", None, None, false).clicked() {
                            header_footer_choice = Some((true, true, false));
                        }
                        if menu_item(ui, "关闭首页不同", None, None, false).clicked() {
                            disable_title_page = true;
                        }
                        ui.separator();
                        if menu_item(ui, "编辑偶数页页眉", None, None, false).clicked() {
                            header_footer_choice = Some((false, false, true));
                        }
                        if menu_item(ui, "编辑偶数页页脚", None, None, false).clicked() {
                            header_footer_choice = Some((true, false, true));
                        }
                        if menu_item(ui, "关闭奇偶页不同", None, None, false).clicked() {
                            disable_even_odd = true;
                        }
                    });
                MenuButton::new("分栏")
                    .icon(Icon::Grid)
                    .icon_only(true)
                    .show(ui, |ui| {
                        for (label, count) in [("单栏", 1u8), ("两栏", 2), ("三栏", 3), ("四栏", 4)]
                        {
                            if menu_item(ui, label, None, None, false).clicked() {
                                column_choice = Some(count);
                            }
                        }
                        ui.separator();
                        for (label, space) in [
                            ("栏间距 18 pt", 18.0),
                            ("栏间距 36 pt", 36.0),
                            ("栏间距 54 pt", 54.0),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                column_spacing = Some(space);
                            }
                        }
                        ui.separator();
                        let separator_label = if column_separator_on {
                            "隐藏栏间分隔线"
                        } else {
                            "显示栏间分隔线"
                        };
                        if menu_item(ui, separator_label, None, None, false).clicked() {
                            column_separator = Some(!column_separator_on);
                        }
                    });
                MenuButton::new("页面边框")
                    .icon(Icon::Square)
                    .icon_only(true)
                    .show(ui, |ui| {
                        for (label, preset) in [
                            ("细边框", WordPageBorder::Thin),
                            ("粗边框", WordPageBorder::Thick),
                            ("无边框", WordPageBorder::None),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                page_border_choice = Some(preset);
                            }
                        }
                    });
                MenuButton::new("页码")
                    .icon(Icon::List)
                    .icon_only(true)
                    .show(ui, |ui| {
                        for (label, style) in [
                            ("数字页码", WordPageNumber::Number),
                            ("页码 / 总页数", WordPageNumber::PageOf),
                            ("第 X 页 / 共 Y 页", WordPageNumber::ChinesePageOf),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                page_number_choice = Some(Some(style));
                            }
                        }
                        ui.separator();
                        for (label, format) in [
                            ("阿拉伯数字页码", WordPageNumberFormat::Decimal),
                            ("小写罗马数字页码", WordPageNumberFormat::LowerRoman),
                            ("大写罗马数字页码", WordPageNumberFormat::UpperRoman),
                            ("小写字母页码", WordPageNumberFormat::LowerLetter),
                            ("大写字母页码", WordPageNumberFormat::UpperLetter),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                page_number_format_choice = Some(format);
                            }
                        }
                        ui.separator();
                        if menu_item(ui, "从第 1 页开始编号", None, None, false).clicked() {
                            page_number_start_choice = Some(Some(1));
                        }
                        if menu_item(ui, "清除起始页码", None, None, false).clicked() {
                            page_number_start_choice = Some(None);
                        }
                        ui.separator();
                        if menu_item(ui, "移除页码", None, None, false).clicked() {
                            page_number_choice = Some(None);
                        }
                    });
                MenuButton::new("水印")
                    .icon(Icon::Sparkles)
                    .icon_only(true)
                    .show(ui, |ui| {
                        for (label, text) in [
                            ("草稿", "DRAFT"),
                            ("机密", "CONFIDENTIAL"),
                            ("内部资料", "内部资料"),
                        ] {
                            if menu_item(ui, label, None, None, false).clicked() {
                                watermark_choice = Some(text.to_owned());
                            }
                        }
                        ui.separator();
                        if menu_item(ui, "移除水印", None, None, false).clicked() {
                            watermark_choice = Some(String::new());
                        }
                    });
            });
            ribbon_divider(ui);
            ribbon_group(ui, "表格", |ui| {
                MenuButton::new("表格行列")
                    .icon(Icon::Grid)
                    .icon_only(true)
                    .show(ui, |ui| {
                        let enabled = selected_cell.is_some();
                        for (label, op) in [
                            ("在上方插入行", TableOp::InsertRowBefore),
                            ("在下方插入行", TableOp::InsertRowAfter),
                            ("删除当前行", TableOp::DeleteRow),
                            ("在左侧插入列", TableOp::InsertColumnBefore),
                            ("在右侧插入列", TableOp::InsertColumnAfter),
                            ("删除当前列", TableOp::DeleteColumn),
                            ("向右合并单元格", TableOp::MergeRight),
                            ("向下合并单元格", TableOp::MergeDown),
                            ("拆分单元格", TableOp::SplitCell),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_op = Some(op);
                            }
                        }
                        ui.separator();
                        for (label, op) in [
                            ("当前列加宽 24 pt", TableOp::WidenColumn),
                            ("当前列缩窄 24 pt", TableOp::NarrowColumn),
                            ("平均分布列宽", TableOp::DistributeColumns),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_op = Some(op);
                            }
                        }
                        ui.separator();
                        if menu_item(ui, "删除当前表格", None, None, !enabled).clicked() && enabled
                        {
                            delete_table = selected_cell.map(|(table, _, _)| table);
                        }
                    });
                MenuButton::new("表格样式")
                    .icon(Icon::Palette)
                    .icon_only(true)
                    .show(ui, |ui| {
                        let enabled = selected_cell.is_some();
                        for (label, op) in [
                            ("浅强调底纹", TableStyleOp::ShadeAccent),
                            ("浅灰底纹", TableStyleOp::ShadeGray),
                            ("清除底纹", TableStyleOp::ShadeClear),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_style = Some(op);
                            }
                        }
                        ui.separator();
                        for (label, op) in [
                            ("所有边框", TableStyleOp::BordersAll),
                            ("外边框", TableStyleOp::BordersOuter),
                            ("无边框", TableStyleOp::BordersNone),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_style = Some(op);
                            }
                        }
                        ui.separator();
                        for (label, op) in [
                            ("单元格顶端对齐", TableStyleOp::AlignTop),
                            ("单元格垂直居中", TableStyleOp::AlignCenter),
                            ("单元格底端对齐", TableStyleOp::AlignBottom),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_style = Some(op);
                            }
                        }
                        ui.separator();
                        for (label, op) in [
                            ("重复表头行", TableStyleOp::HeaderOn),
                            ("取消重复表头", TableStyleOp::HeaderOff),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_style = Some(op);
                            }
                        }
                        ui.separator();
                        for (label, op) in [
                            ("单元格所有边框", TableStyleOp::CellBorderAll),
                            ("单元格下边框", TableStyleOp::CellBorderBottom),
                            ("清除单元格边框", TableStyleOp::CellBorderNone),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_style = Some(op);
                            }
                        }
                    });
                MenuButton::new("表格布局")
                    .icon(Icon::Grid)
                    .icon_only(true)
                    .show(ui, |ui| {
                        let enabled = selected_cell.is_some();
                        for (label, op) in [
                            ("行高 24 pt", TableStyleOp::RowHeight24),
                            ("行高 36 pt", TableStyleOp::RowHeight36),
                            ("固定行高 36 pt", TableStyleOp::RowHeightExact),
                            ("自动行高", TableStyleOp::RowHeightClear),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_style = Some(op);
                            }
                        }
                        ui.separator();
                        for (label, op) in [
                            ("禁止跨页断行", TableStyleOp::CantSplitOn),
                            ("允许跨页断行", TableStyleOp::CantSplitOff),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_style = Some(op);
                            }
                        }
                        ui.separator();
                        for (label, op) in [
                            ("窄边距", TableStyleOp::MarginNarrow),
                            ("常规边距", TableStyleOp::MarginNormal),
                            ("宽边距", TableStyleOp::MarginWide),
                            ("清除单元格边距", TableStyleOp::MarginClear),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_style = Some(op);
                            }
                        }
                        ui.separator();
                        for (label, op) in [
                            ("单元格横排文字", TableStyleOp::DirectionHorizontal),
                            ("单元格竖排（顺时针）", TableStyleOp::DirectionClockwise),
                            (
                                "单元格竖排（逆时针）",
                                TableStyleOp::DirectionCounterClockwise,
                            ),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_style = Some(op);
                            }
                        }
                        ui.separator();
                        for (label, op) in [
                            ("表格左对齐", TableStyleOp::TableAlignLeft),
                            ("表格居中", TableStyleOp::TableAlignCenter),
                            ("表格右对齐", TableStyleOp::TableAlignRight),
                            ("表格自动调整", TableStyleOp::TableAutofit),
                            ("表格固定布局", TableStyleOp::TableFixed),
                        ] {
                            if menu_item(ui, label, None, None, !enabled).clicked() && enabled {
                                table_style = Some(op);
                            }
                        }
                    });
            });
            if self.dirty {
                ui.add_space(8.0);
                ribbon_group(ui, "状态", |ui| {
                    ui.label(
                        RichText::new("已修改")
                            .font(theme.small_font())
                            .color(theme.palette.accent),
                    );
                });
            }
        });

        if toggle_hyperlink {
            self.hyperlink_open = !self.hyperlink_open;
        }
        if let Some(preset) = page_border_choice {
            match self.document.set_page_border(preset) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if let Some(size) = page_size {
            match self.document.set_page_size(size) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if let Some(style) = page_number_choice {
            let result = match style {
                Some(style) => self.document.set_footer_page_number(style),
                None => self.document.clear_footer_page_number(),
            };
            match result {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if let Some(format) = page_number_format_choice {
            match self.document.set_page_number_format(format) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if let Some(start) = page_number_start_choice {
            match self.document.set_page_number_start(start) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if let Some(alignment) = vertical_align_choice {
            match self.document.set_section_vertical_alignment(alignment) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if let Some(count) = column_choice {
            match self.document.set_section_columns(count) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if let Some(space) = column_spacing {
            match self.document.set_section_column_spacing(space) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if let Some(enabled) = column_separator {
            match self.document.set_section_column_separator(enabled) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if let Some(text) = watermark_choice {
            let result = if text.is_empty() {
                self.document.clear_watermark()
            } else {
                self.document.set_watermark_text(&text)
            };
            match result {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if let Some(kind) = note_choice {
            self.note_bar_open = true;
            self.note_kind = kind;
            self.note_editing_id = None;
            self.note_text.clear();
            self.note_status = None;
        }
        if let Some((footer, first, even)) = header_footer_choice {
            self.header_footer_open = true;
            self.header_footer_footer = footer;
            self.header_footer_first = first;
            self.header_footer_even = even;
            self.header_footer_text = match (first, even, footer) {
                (true, _, true) => self.document.first_page_footer_text().unwrap_or_default(),
                (true, _, false) => self.document.first_page_header_text().unwrap_or_default(),
                (_, true, true) => self.document.even_page_footer_text().unwrap_or_default(),
                (_, true, false) => self.document.even_page_header_text().unwrap_or_default(),
                (_, _, true) => self.document.footer_text().unwrap_or_default(),
                (_, _, false) => self.document.header_text().unwrap_or_default(),
            };
            self.header_footer_status = None;
        }
        if disable_title_page {
            match self.document.set_title_page(false) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if disable_even_odd {
            match self.document.set_even_odd_headers(false) {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if page_orientation.is_some() || page_margin.is_some() {
            let result = if let Some(landscape) = page_orientation {
                self.document.set_page_orientation(landscape)
            } else if let Some(margin) = page_margin {
                self.document.set_page_margins(margin)
            } else {
                Ok(())
            };
            match result {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                    let count = self.document.block_count();
                    self.selected_paragraph = self
                        .selected_paragraph
                        .map(|index| index.min(count.saturating_sub(1)));
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if insert_image {
            if let Some(index) = selected {
                let picked = self.image_picker.as_ref().and_then(|picker| picker());
                if let Some((bytes, content_type)) = picked {
                    match self.document.insert_image_paragraph(
                        index,
                        false,
                        bytes,
                        &content_type,
                        "",
                    ) {
                        Ok(()) => {
                            self.selected_paragraph = Some(index + 1);
                            self.dirty = true;
                            self.pages.clear();
                            self.order.clear();
                            self.render_error = None;
                            self.editing = None;
                            if !self.search.is_empty() {
                                self.search_hits = self.document.search_paragraphs(&self.search);
                                if self.search_hits.is_empty() {
                                    self.search_index = 0;
                                } else {
                                    self.search_index =
                                        self.search_index.min(self.search_hits.len() - 1);
                                }
                            }
                        }
                        Err(error) => self.render_error = Some(error.to_string()),
                    }
                }
            }
        }
        if let (Some(op), Some((table, row, col))) = (table_style, selected_cell) {
            let accent = color_hex(theme.palette.accent_tint);
            let gray = color_hex(theme.palette.fill_secondary);
            let result = match op {
                TableStyleOp::ShadeAccent => {
                    self.document
                        .set_table_cell_shading(table, row, col, Some(&accent))
                }
                TableStyleOp::ShadeGray => {
                    self.document
                        .set_table_cell_shading(table, row, col, Some(&gray))
                }
                TableStyleOp::ShadeClear => {
                    self.document.set_table_cell_shading(table, row, col, None)
                }
                TableStyleOp::BordersAll => self
                    .document
                    .set_table_borders(table, WordTableBorders::All),
                TableStyleOp::BordersOuter => self
                    .document
                    .set_table_borders(table, WordTableBorders::Outer),
                TableStyleOp::BordersNone => self
                    .document
                    .set_table_borders(table, WordTableBorders::None),
                TableStyleOp::AlignTop => self.document.set_table_cell_vertical_align(
                    table,
                    row,
                    col,
                    WordCellVerticalAlign::Top,
                ),
                TableStyleOp::AlignCenter => self.document.set_table_cell_vertical_align(
                    table,
                    row,
                    col,
                    WordCellVerticalAlign::Center,
                ),
                TableStyleOp::AlignBottom => self.document.set_table_cell_vertical_align(
                    table,
                    row,
                    col,
                    WordCellVerticalAlign::Bottom,
                ),
                TableStyleOp::HeaderOn => self.document.set_table_header_row(table, true),
                TableStyleOp::HeaderOff => self.document.set_table_header_row(table, false),
                TableStyleOp::RowHeight24 => {
                    self.document
                        .set_table_row_height(table, row, 24.0, WordRowHeightRule::AtLeast)
                }
                TableStyleOp::RowHeight36 => {
                    self.document
                        .set_table_row_height(table, row, 36.0, WordRowHeightRule::AtLeast)
                }
                TableStyleOp::RowHeightExact => {
                    self.document
                        .set_table_row_height(table, row, 36.0, WordRowHeightRule::Exact)
                }
                TableStyleOp::RowHeightClear => self.document.clear_table_row_height(table, row),
                TableStyleOp::CantSplitOn => {
                    self.document.set_table_row_cant_split(table, row, true)
                }
                TableStyleOp::CantSplitOff => {
                    self.document.set_table_row_cant_split(table, row, false)
                }
                TableStyleOp::MarginNarrow => {
                    self.document
                        .set_table_cell_margin(table, row, col, Some(4.0))
                }
                TableStyleOp::MarginNormal => {
                    self.document
                        .set_table_cell_margin(table, row, col, Some(8.0))
                }
                TableStyleOp::MarginWide => {
                    self.document
                        .set_table_cell_margin(table, row, col, Some(16.0))
                }
                TableStyleOp::MarginClear => {
                    self.document.set_table_cell_margin(table, row, col, None)
                }
                TableStyleOp::DirectionHorizontal => self.document.set_table_cell_text_direction(
                    table,
                    row,
                    col,
                    WordCellTextDirection::Horizontal,
                ),
                TableStyleOp::DirectionClockwise => self.document.set_table_cell_text_direction(
                    table,
                    row,
                    col,
                    WordCellTextDirection::Clockwise,
                ),
                TableStyleOp::DirectionCounterClockwise => {
                    self.document.set_table_cell_text_direction(
                        table,
                        row,
                        col,
                        WordCellTextDirection::CounterClockwise,
                    )
                }
                TableStyleOp::CellBorderAll => {
                    self.document
                        .set_table_cell_borders(table, row, col, WordCellBorder::All)
                }
                TableStyleOp::CellBorderBottom => {
                    self.document
                        .set_table_cell_borders(table, row, col, WordCellBorder::Bottom)
                }
                TableStyleOp::CellBorderNone => {
                    self.document
                        .set_table_cell_borders(table, row, col, WordCellBorder::None)
                }
                TableStyleOp::TableAlignLeft => self
                    .document
                    .set_table_alignment(table, WordTableAlignment::Left),
                TableStyleOp::TableAlignCenter => self
                    .document
                    .set_table_alignment(table, WordTableAlignment::Center),
                TableStyleOp::TableAlignRight => self
                    .document
                    .set_table_alignment(table, WordTableAlignment::Right),
                TableStyleOp::TableAutofit => self
                    .document
                    .set_table_layout(table, WordTableLayout::Autofit),
                TableStyleOp::TableFixed => self
                    .document
                    .set_table_layout(table, WordTableLayout::Fixed),
            };
            match result {
                Ok(()) => {
                    self.dirty = true;
                    self.pages.clear();
                    self.order.clear();
                    self.render_error = None;
                    self.editing = None;
                }
                Err(error) => self.render_error = Some(error.to_string()),
            }
        }
        if undo_requested || redo_requested {
            self.apply_history(undo_requested);
            return;
        }
        if let Some(index) = selected {
            let mut changed = false;
            if let Some(value) = highlight {
                let result = if let Some((start, end)) = active_range {
                    self.document.format_range(
                        index,
                        start,
                        end,
                        WordRunFormat {
                            highlight: Some(value.clone()),
                            ..Default::default()
                        },
                    )
                } else {
                    self.document
                        .set_paragraph_highlight(index, value.as_deref())
                };
                match result {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(value) = baseline {
                let result = if let Some((start, end)) = active_range {
                    self.document.format_range(
                        index,
                        start,
                        end,
                        WordRunFormat {
                            baseline: Some(value),
                            ..Default::default()
                        },
                    )
                } else {
                    self.document.set_paragraph_baseline(index, value)
                };
                match result {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(value) = caps_choice {
                let result = if let Some((start, end)) = active_range {
                    self.document.format_range(
                        index,
                        start,
                        end,
                        WordRunFormat {
                            caps: Some(value),
                            ..Default::default()
                        },
                    )
                } else {
                    self.document.set_paragraph_caps(index, value)
                };
                match result {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(value) = hidden_choice {
                let result = if let Some((start, end)) = active_range {
                    self.document.format_range(
                        index,
                        start,
                        end,
                        WordRunFormat {
                            hidden: Some(value),
                            ..Default::default()
                        },
                    )
                } else {
                    self.document.set_paragraph_hidden(index, value)
                };
                match result {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(value) = paragraph_shading_choice {
                match self.document.set_paragraph_shading(index, value.as_deref()) {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(value) = paragraph_border_choice {
                match self.document.set_paragraph_borders(index, value) {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(value) = underline {
                self.underline = value;
                let result = if let Some((start, end)) = active_range {
                    self.document.format_range(
                        index,
                        start,
                        end,
                        WordRunFormat {
                            underline: Some(value),
                            ..Default::default()
                        },
                    )
                } else {
                    self.document.set_paragraph_underline(index, value)
                };
                match result {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(value) = strike {
                self.strike = value;
                let result = if let Some((start, end)) = active_range {
                    self.document.format_range(
                        index,
                        start,
                        end,
                        WordRunFormat {
                            strike: Some(value),
                            ..Default::default()
                        },
                    )
                } else {
                    self.document.set_paragraph_strike(index, value)
                };
                match result {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(spacing) = character_spacing {
                let result = if let Some((start, end)) = active_range {
                    self.document.format_range(
                        index,
                        start,
                        end,
                        WordRunFormat {
                            character_spacing: Some(spacing),
                            ..Default::default()
                        },
                    )
                } else {
                    self.document
                        .set_paragraph_character_spacing(index, spacing)
                };
                match result {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(family) = &font_family {
                let result = if let Some((start, end)) = active_range {
                    self.document.format_range(
                        index,
                        start,
                        end,
                        WordRunFormat {
                            font_family: Some(family.clone()),
                            ..Default::default()
                        },
                    )
                } else {
                    self.document
                        .set_paragraph_font_family(index, family.as_deref())
                };
                match result {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(size) = font_size {
                let result = if let Some((start, end)) = active_range {
                    self.document.format_range(
                        index,
                        start,
                        end,
                        WordRunFormat {
                            font_size: Some(size),
                            ..Default::default()
                        },
                    )
                } else {
                    self.document.set_paragraph_font_size(index, size)
                };
                match result {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(color) = &text_color {
                let result = if let Some((start, end)) = active_range {
                    self.document.format_range(
                        index,
                        start,
                        end,
                        WordRunFormat {
                            color: Some(color.clone()),
                            ..Default::default()
                        },
                    )
                } else {
                    self.document.set_paragraph_color(index, color)
                };
                match result {
                    Ok(()) => changed = true,
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if changed {
                self.dirty = true;
                self.pages.clear();
                self.order.clear();
            }
            if let Some(value) = &style {
                match self.document.set_paragraph_style(index, value) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(multiplier) = line_spacing {
                match self.document.set_paragraph_line_spacing(index, multiplier) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some((before, after)) = paragraph_spacing {
                match self.document.set_paragraph_spacing(index, before, after) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(delta) = indent_delta {
                match self.document.adjust_paragraph_indent(index, delta) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(op) = indent_op {
                let mut indent = self.document.paragraph_indent(index);
                match op {
                    IndentOp::FirstLine => indent.first_line = 24.0,
                    IndentOp::Hanging => {
                        indent.left = indent.left.max(24.0);
                        indent.first_line = -24.0;
                    }
                    IndentOp::Right => indent.right = 24.0,
                    IndentOp::Clear => indent = WordParagraphIndent::default(),
                }
                match self.document.set_paragraph_indent(index, indent) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(op) = tab_op {
                let mut stops = self.document.paragraph_tab_stops(index);
                match op {
                    TabOp::Left72 => {
                        stops.retain(|stop| (stop.position - 72.0).abs() > 0.1);
                        stops.push(WordTabStop {
                            position: 72.0,
                            alignment: WordTabAlignment::Left,
                            leader: WordTabLeader::None,
                        });
                    }
                    TabOp::Dot144 => {
                        stops.retain(|stop| (stop.position - 144.0).abs() > 0.1);
                        stops.push(WordTabStop {
                            position: 144.0,
                            alignment: WordTabAlignment::Left,
                            leader: WordTabLeader::Dot,
                        });
                    }
                    TabOp::Center216 => {
                        stops.retain(|stop| (stop.position - 216.0).abs() > 0.1);
                        stops.push(WordTabStop {
                            position: 216.0,
                            alignment: WordTabAlignment::Center,
                            leader: WordTabLeader::None,
                        });
                    }
                    TabOp::Right288 => {
                        stops.retain(|stop| (stop.position - 288.0).abs() > 0.1);
                        stops.push(WordTabStop {
                            position: 288.0,
                            alignment: WordTabAlignment::Right,
                            leader: WordTabLeader::None,
                        });
                    }
                    TabOp::Clear => stops.clear(),
                }
                match self.document.set_paragraph_tab_stops(index, stops) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(enabled) = keep_with_next_choice {
                match self.document.set_paragraph_keep_with_next(index, enabled) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(enabled) = keep_lines_choice {
                match self
                    .document
                    .set_paragraph_keep_lines_together(index, enabled)
                {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(enabled) = widow_choice {
                match self.document.set_paragraph_widow_control(index, enabled) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(enabled) = page_break_before {
                match self
                    .document
                    .set_paragraph_page_break_before(index, enabled)
                {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(list) = paragraph_list {
                match self.document.set_paragraph_list(index, list) {
                    Ok(()) => {
                        self.editing = None;
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(increase) = list_level {
                let current = self.document.paragraph_list_level(index).unwrap_or(0) as i32;
                let target = (current + if increase { 1 } else { -1 }).clamp(0, 8) as u8;
                match self.document.set_paragraph_list_level(index, target) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                        self.editing = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(enabled) = paragraph_bidi {
                match self.document.set_paragraph_bidi(index, enabled) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                        self.editing = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(up) = move_paragraph {
                match self.document.move_paragraph(index, up) {
                    Ok(()) => {
                        self.editing = None;
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some((rows, cols)) = insert_table {
                match self.document.insert_table(index, false, rows, cols) {
                    Ok(()) => {
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some((before, text)) = insert {
                match self.document.insert_paragraph(index, before, &text) {
                    Ok(()) => {
                        self.selected_paragraph = Some(if before { index } else { index + 1 });
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if delete {
                match self.document.delete_paragraph(index) {
                    Ok(()) => {
                        let count = self.document.block_count();
                        self.selected_paragraph = (count > 0).then_some(index.min(count - 1));
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(table_index) = delete_table {
                match self.document.delete_table(table_index) {
                    Ok(()) => {
                        self.selected_paragraph = None;
                        self.editing = None;
                        self.dirty = true;
                        self.pages.clear();
                        self.order.clear();
                        self.render_error = None;
                    }
                    Err(error) => self.render_error = Some(error.to_string()),
                }
            }
            if let Some(op) = table_op {
                if let Some((table, row, col)) = selected_cell {
                    let result = match op {
                        TableOp::InsertRowBefore => {
                            self.document.insert_table_row(table, row, true)
                        }
                        TableOp::InsertRowAfter => {
                            self.document.insert_table_row(table, row, false)
                        }
                        TableOp::DeleteRow => self.document.delete_table_row(table, row),
                        TableOp::InsertColumnBefore => {
                            self.document.insert_table_column(table, col, true)
                        }
                        TableOp::InsertColumnAfter => {
                            self.document.insert_table_column(table, col, false)
                        }
                        TableOp::DeleteColumn => self.document.delete_table_column(table, col),
                        TableOp::MergeRight => {
                            self.document.merge_table_cells_right(table, row, col)
                        }
                        TableOp::MergeDown => self.document.merge_table_cells_down(table, row, col),
                        TableOp::SplitCell => self.document.split_table_cell(table, row, col),
                        TableOp::WidenColumn => self
                            .document
                            .adjust_table_column_width(table, row, col, 24.0),
                        TableOp::NarrowColumn => self
                            .document
                            .adjust_table_column_width(table, row, col, -24.0),
                        TableOp::DistributeColumns => self.document.distribute_table_columns(table),
                    };
                    match result {
                        Ok(()) => {
                            self.selected_paragraph = None;
                            self.editing = None;
                            self.dirty = true;
                            self.pages.clear();
                            self.order.clear();
                            self.render_error = None;
                        }
                        Err(error) => self.render_error = Some(error.to_string()),
                    }
                }
            }
            if bold.is_some() || italic.is_some() || alignment.is_some() {
                if let Some(value) = bold {
                    self.bold = value;
                }
                if let Some(value) = italic {
                    self.italic = value;
                }
                if let Some((start, end)) = active_range {
                    if bold.is_some() || italic.is_some() {
                        match self.document.format_range(
                            index,
                            start,
                            end,
                            WordRunFormat {
                                bold,
                                italic,
                                ..Default::default()
                            },
                        ) {
                            Ok(()) => {
                                self.dirty = true;
                                self.pages.clear();
                                self.order.clear();
                                self.render_error = None;
                            }
                            Err(error) => self.render_error = Some(error.to_string()),
                        }
                    }
                    if let Some(alignment) = alignment {
                        match self
                            .document
                            .format_paragraph(index, None, None, Some(alignment))
                        {
                            Ok(()) => {
                                self.dirty = true;
                                self.pages.clear();
                                self.order.clear();
                                self.render_error = None;
                            }
                            Err(error) => self.render_error = Some(error.to_string()),
                        }
                    }
                } else {
                    match self
                        .document
                        .format_paragraph(index, bold, italic, alignment)
                    {
                        Ok(()) => {
                            self.dirty = true;
                            self.pages.clear();
                            self.order.clear();
                            self.render_error = None;
                        }
                        Err(error) => self.render_error = Some(error.to_string()),
                    }
                }
            }
        }
    }

    fn show_editor(&mut self, ui: &mut egui::Ui) {
        let Some(mut editing) = self.editing.take() else {
            return;
        };
        let theme = theme(ui.ctx());
        let mut buffer = std::mem::take(&mut editing.buffer);
        let mut commit = false;
        let mut cancel = false;
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .stroke(egui::Stroke::new(1.0, theme.palette.border_hairline))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("编辑段落")
                            .font(theme.small_font())
                            .color(theme.palette.label_secondary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        commit = Button::new("提交")
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked();
                        cancel = Button::new("取消")
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked();
                    });
                });
                let output = egui::TextEdit::multiline(&mut buffer)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .show(ui);
                if editing.focus {
                    output.response.request_focus();
                    editing.focus = false;
                }
                editing.selection = output.cursor_range.and_then(|range| {
                    let [start, end] = range.sorted_cursors();
                    let (start, end) = (start.index.0, end.index.0);
                    (start < end).then_some((start, end))
                });
                if ui.input(|input| input.key_pressed(egui::Key::Enter) && input.modifiers.command)
                {
                    commit = true;
                }
            });
        editing.buffer = buffer;
        if commit {
            self.editing = Some(editing);
            self.commit();
        } else if !cancel {
            self.editing = Some(editing);
        }
    }

    /// Commit the open paragraph editor and lay the document out again.
    pub fn commit(&mut self) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        match self
            .document
            .set_paragraph_text(editing.index, &editing.buffer)
        {
            Ok(()) => {
                self.dirty = true;
                self.pages.clear();
                self.order.clear();
                self.render_error = None;
            }
            Err(error) => self.render_error = Some(error.to_string()),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// The edited document as the engine saves it.
    pub fn save_bytes(&self) -> Result<Vec<u8>, WordError> {
        Ok(self.document.source().to_vec())
    }

    /// The page's texture, rendering it if this frame still has budget.
    fn ensure_page(
        &mut self,
        ctx: &egui::Context,
        page: usize,
        scale: f32,
    ) -> Option<TextureHandle> {
        let bucket = (scale * 10.0).round() as u32;
        if let Some(texture) = self.pages.get(&(page, bucket)) {
            return Some(texture.clone());
        }
        if self.rendered_this_frame {
            return None;
        }
        self.rendered_this_frame = true;
        match self.document.render_page(page, scale) {
            Ok((pixels, width, height)) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [width as usize, height as usize],
                    &pixels,
                );
                let texture = ctx.load_texture(
                    format!("danmo-word-page-{page}-{bucket}"),
                    image,
                    TextureOptions::LINEAR,
                );
                self.pages.insert((page, bucket), texture.clone());
                self.order.push((page, bucket));
                while self.order.len() > MAX_CACHED_PAGES {
                    let oldest = self.order.remove(0);
                    self.pages.remove(&oldest);
                }
                Some(texture)
            }
            Err(error) => {
                self.render_error = Some(error.to_string());
                None
            }
        }
    }
}

impl DocumentView for WordView {
    fn meta(&self) -> &DocumentMeta {
        &self.meta
    }

    fn snapshot(&self) -> Option<EngineSnapshot> {
        None
    }

    fn show(&mut self, ui: &mut Ui) {
        WordView::show(self, ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

    #[test]
    fn parses_paragraphs_headings_and_tables() {
        let document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert_eq!(document.title(), "Danmo UI 文档 Surface");
        assert!(document.table_count() >= 1);
        assert!(document.plain_text().contains("Native UI"));
        assert!(document.plain_text().contains("Phase 2"));
    }

    #[test]
    fn lays_out_and_renders_pages() {
        let document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert_eq!(document.page_count(), 1);
        let (pixels, width, height) = document.render_page(0, 1.0).expect("render page");
        assert!(width > 600 && height > 800);
        assert_eq!(pixels.len(), (width * height * 4) as usize);
        assert!((document.page_aspect(0) - width as f32 / height as f32).abs() < 0.02);
    }

    #[test]
    fn edits_a_paragraph_through_the_engine() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = (40..800)
            .step_by(16)
            .flat_map(|x| (40..1000).step_by(8).map(move |y| (x as f32, y as f32)))
            .find_map(|(x, y)| document.paragraph_at(0, x, y))
            .expect("a paragraph under the page");
        document
            .set_paragraph_text(index, "改过的段落")
            .expect("edit paragraph");
        assert!(document.plain_text().contains("改过的段落"));
        assert!(!document.save_bytes().expect("save").is_empty());
    }

    #[test]
    fn formats_a_paragraph_through_the_model() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        document
            .format_paragraph(0, Some(true), Some(true), Some("center"))
            .expect("format");
        let paragraphs = document.text.paragraphs();
        let first = paragraphs.first().expect("paragraph");
        assert_eq!(
            first.formatting.as_ref().and_then(|f| f.alignment.clone()),
            Some("center".to_owned())
        );
        document.render_page(0, 0.5).expect("render after format");
        document
            .set_paragraph_font_size(0, 16.0)
            .expect("font size");
        document.set_paragraph_color(0, "#ff0000").expect("color");
        document
            .set_paragraph_underline(0, true)
            .expect("underline");
        document.set_paragraph_strike(0, true).expect("strike");
        let first = document.text.paragraphs()[0];
        let run = first
            .content
            .iter()
            .find_map(|content| match content {
                betteroffice_docx::ParagraphContent::Inline(
                    betteroffice_docx::InlineNode::Run(run),
                ) => Some(run),
                _ => None,
            })
            .expect("run");
        let formatting = run.formatting.as_ref().expect("formatting");
        assert_eq!(formatting.font_size, Some(16.0));
        assert_eq!(
            formatting
                .color
                .as_ref()
                .and_then(|color| color.rgb.as_deref()),
            Some("FF0000")
        );
        assert_eq!(
            formatting
                .underline
                .as_ref()
                .map(|value| value.style.as_str()),
            Some("single")
        );
        assert_eq!(formatting.strike, Some(true));
    }

    #[test]
    fn styles_and_paragraph_edits_persist() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        document
            .set_paragraph_style(1, "Heading1")
            .expect("set style");
        assert_eq!(
            document.text.paragraphs()[1]
                .formatting
                .as_ref()
                .and_then(|formatting| formatting.style_id.clone()),
            Some("Heading1".to_owned())
        );
        let before = document.text.paragraphs().len();
        document
            .insert_paragraph(0, false, "新插入段落")
            .expect("insert");
        assert_eq!(document.text.paragraphs().len(), before + 1);
        assert!(document.plain_text().contains("新插入段落"));
        document.delete_paragraph(1).expect("delete");
        assert_eq!(document.text.paragraphs().len(), before);
        document.render_page(0, 0.5).expect("render after edits");
    }

    #[test]
    fn insert_paragraph_applies_style_and_appends_at_end() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let total = document.paragraph_entries().len();
        let new_index = document
            .insert_paragraph_with_style(total, false, "文末新增段落", Some("Heading2"))
            .expect("append at end");
        assert_eq!(new_index, total);
        let entries = document.paragraph_entries();
        assert_eq!(entries.len(), total + 1);
        assert_eq!(entries[new_index].text, "文末新增段落");
        assert_eq!(entries[new_index].style.as_deref(), Some("Heading2"));
        assert!(document
            .insert_paragraph_with_style(total + 2, false, "越界", None)
            .is_err());
        assert!(document
            .insert_paragraph_with_style(total + 1, true, "越界", None)
            .is_err());
    }

    #[test]
    fn word_edit_indexes_match_paragraph_entries_across_tables() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        document.insert_table(0, false, 1, 2).expect("insert table");
        let entries = document.paragraph_entries();
        let cell_index = (0..entries.len())
            .find(|&index| document.table_cell_of_paragraph(index).is_some())
            .expect("table cell paragraph");
        document
            .set_paragraph_style(cell_index, "QuoteBlock")
            .expect("style cell paragraph");
        assert_eq!(
            document.paragraph_entries()[cell_index].style.as_deref(),
            Some("QuoteBlock")
        );
        let new_index = document
            .insert_paragraph_with_style(cell_index, false, "表后新段", None)
            .expect("insert after table paragraph");
        let entries = document.paragraph_entries();
        assert_eq!(entries[new_index].text, "表后新段");
        assert!(document.table_cell_of_paragraph(new_index).is_none());
        document
            .delete_paragraph(new_index)
            .expect("delete inserted");
        assert_eq!(document.paragraph_entries().len(), entries.len() - 1);
        let tables_before = document.table_count();
        document
            .delete_paragraph(cell_index)
            .expect("delete cell paragraph");
        assert_eq!(document.table_count(), tables_before);
    }

    #[test]
    fn inserts_a_table_through_the_model() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let before = document.table_count();
        document.insert_table(0, false, 2, 3).expect("insert table");
        assert_eq!(document.table_count(), before + 1);
        assert!(!document.save_bytes().expect("save").is_empty());
        document.render_page(0, 0.5).expect("render after table");
    }

    #[test]
    fn formats_highlight_baseline_paragraph_shading_and_borders() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("paragraph")
            .index;
        assert_eq!(document.paragraph_highlight(index), None);
        assert_eq!(document.paragraph_baseline(index), WordBaseline::Normal);
        document
            .set_paragraph_highlight(index, Some("#fff3b0"))
            .expect("highlight");
        assert_eq!(
            document.paragraph_highlight(index).as_deref(),
            Some("#fff3b0")
        );
        document
            .set_paragraph_baseline(index, WordBaseline::Superscript)
            .expect("superscript");
        assert_eq!(
            document.paragraph_baseline(index),
            WordBaseline::Superscript
        );
        document
            .set_paragraph_shading(index, Some("#eef6ff"))
            .expect("paragraph shading");
        assert_eq!(
            document.paragraph_shading(index).as_deref(),
            Some("#eef6ff")
        );
        document
            .set_paragraph_borders(index, WordParagraphBorder::Box)
            .expect("paragraph borders");
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen formatting");
        assert_eq!(
            reopened.paragraph_highlight(index).as_deref(),
            Some("#fff3b0")
        );
        assert_eq!(
            reopened.paragraph_baseline(index),
            WordBaseline::Superscript
        );
        assert_eq!(
            reopened.paragraph_shading(index).as_deref(),
            Some("#eef6ff")
        );
        assert!(reopened.render_page(0, 0.5).is_ok());
        let mut reopened = reopened;
        reopened
            .set_paragraph_highlight(index, None)
            .expect("clear highlight");
        reopened
            .set_paragraph_baseline(index, WordBaseline::Normal)
            .expect("normal baseline");
        reopened
            .set_paragraph_borders(index, WordParagraphBorder::None)
            .expect("clear borders");
        assert_eq!(reopened.paragraph_highlight(index), None);
        assert_eq!(reopened.paragraph_baseline(index), WordBaseline::Normal);
        assert!(document
            .set_paragraph_highlight(index, Some("bad"))
            .is_err());
    }

    #[test]
    fn sets_and_clears_page_borders() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let before = document.render_page(0, 0.5).expect("render before");
        document
            .set_page_border(WordPageBorder::Thin)
            .expect("thin border");
        let bordered = document.render_page(0, 0.5).expect("render bordered");
        assert_ne!(before.0, bordered.0);
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen bordered docx");
        assert!(reopened
            .text
            .body()
            .final_section_properties
            .as_ref()
            .and_then(|props| props.page_borders.as_ref())
            .is_some());
        document
            .set_page_border(WordPageBorder::Thick)
            .expect("thick border");
        assert!(document.render_page(0, 0.5).is_ok());
        document
            .set_page_border(WordPageBorder::None)
            .expect("clear border");
        let cleared = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen cleared docx");
        assert!(cleared
            .text
            .body()
            .final_section_properties
            .as_ref()
            .and_then(|props| props.page_borders.as_ref())
            .is_none());
    }

    #[test]
    fn sets_page_number_format_start_and_vertical_alignment() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert_eq!(document.page_number_format(), WordPageNumberFormat::Decimal);
        assert_eq!(document.page_number_start(), None);
        assert_eq!(
            document.section_vertical_alignment(),
            WordSectionVerticalAlignment::Top
        );
        document
            .set_page_number_format(WordPageNumberFormat::LowerRoman)
            .expect("roman format");
        document.set_page_number_start(Some(3)).expect("start page");
        document
            .set_section_vertical_alignment(WordSectionVerticalAlignment::Center)
            .expect("vertical center");
        assert_eq!(
            document.page_number_format(),
            WordPageNumberFormat::LowerRoman
        );
        assert_eq!(document.page_number_start(), Some(3));
        assert_eq!(
            document.section_vertical_alignment(),
            WordSectionVerticalAlignment::Center
        );
        let mut reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen page numbering");
        assert_eq!(
            reopened.page_number_format(),
            WordPageNumberFormat::LowerRoman
        );
        assert_eq!(reopened.page_number_start(), Some(3));
        assert_eq!(
            reopened.section_vertical_alignment(),
            WordSectionVerticalAlignment::Center
        );
        assert!(reopened.render_page(0, 0.5).is_ok());
        reopened
            .set_footer_page_number(WordPageNumber::PageOf)
            .expect("footer page number");
        assert!(reopened.render_page(0, 0.5).is_ok());
        reopened
            .set_page_number_format(WordPageNumberFormat::UpperLetter)
            .expect("upper letter");
        reopened.set_page_number_start(None).expect("clear start");
        assert_eq!(
            reopened.page_number_format(),
            WordPageNumberFormat::UpperLetter
        );
        assert_eq!(reopened.page_number_start(), None);
        reopened
            .set_section_vertical_alignment(WordSectionVerticalAlignment::Both)
            .expect("vertical both");
        assert_eq!(
            reopened.section_vertical_alignment(),
            WordSectionVerticalAlignment::Both
        );
        assert!(reopened.set_page_number_start(Some(0)).is_err());
        assert!(reopened.set_page_number_start(Some(40_000)).is_err());
        assert!(reopened.render_page(0, 0.5).is_ok());
    }

    #[test]
    fn sets_section_columns() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert_eq!(document.section_columns(), 1);
        let before = document.render_page(0, 0.5).expect("render before");
        document.set_section_columns(2).expect("two columns");
        assert_eq!(document.section_columns(), 2);
        let after = document.render_page(0, 0.5).expect("render columns");
        assert_ne!(before.0, after.0);
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen columns docx");
        assert_eq!(reopened.section_columns(), 2);
        document.set_section_columns(3).expect("three columns");
        assert_eq!(document.section_columns(), 3);
        assert!(document.set_section_columns(0).is_err());
        assert!(document.set_section_columns(5).is_err());
        assert!(document.undo().expect("undo columns"));
        assert_eq!(document.section_columns(), 2);
        assert_eq!(document.section_column_spacing(), 36.0);
        assert!(!document.section_column_separator());
        document
            .set_section_column_spacing(18.0)
            .expect("column spacing");
        assert_eq!(document.section_column_spacing(), 18.0);
        document
            .set_section_column_separator(true)
            .expect("column separator");
        assert!(document.section_column_separator());
        let reopened =
            WordDocument::from_bytes(document.save_bytes().expect("save")).expect("reopen spacing");
        assert_eq!(reopened.section_column_spacing(), 18.0);
        assert!(reopened.section_column_separator());
        assert_eq!(reopened.section_columns(), 2);
        assert!(reopened.render_page(0, 0.5).is_ok());
        assert!(document.set_section_column_spacing(-1.0).is_err());
        assert!(document.set_section_column_spacing(300.0).is_err());
        document
            .set_section_column_separator(false)
            .expect("hide separator");
        assert!(!document.section_column_separator());
    }

    #[test]
    fn sets_and_clears_text_watermark() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert_eq!(document.watermark_text(), None);
        let before = document.render_page(0, 0.5).expect("render before");
        document.set_watermark_text("DRAFT").expect("watermark");
        assert_eq!(document.watermark_text().as_deref(), Some("DRAFT"));
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen watermarked docx");
        assert_eq!(reopened.watermark_text().as_deref(), Some("DRAFT"));
        let after = reopened.render_page(0, 0.5).expect("render watermark");
        assert_ne!(before.0, after.0);
        let mut reopened = reopened;
        reopened.clear_watermark().expect("clear watermark");
        assert_eq!(reopened.watermark_text(), None);
        let cleared = WordDocument::from_bytes(reopened.save_bytes().expect("save"))
            .expect("reopen cleared watermark");
        assert_eq!(cleared.watermark_text(), None);
    }

    #[test]
    fn sets_footer_page_numbers_and_persists() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert_eq!(document.footer_page_number(), None);
        let before = document.render_page(0, 0.5).expect("render before");
        document
            .set_footer_page_number(WordPageNumber::ChinesePageOf)
            .expect("chinese page number");
        assert_eq!(
            document.footer_page_number(),
            Some(WordPageNumber::ChinesePageOf)
        );
        let after = document.render_page(0, 0.5).expect("render chinese footer");
        assert_ne!(before.0, after.0);
        let mut reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen chinese footer");
        assert_eq!(
            reopened.footer_page_number(),
            Some(WordPageNumber::ChinesePageOf)
        );
        reopened
            .set_footer_page_number(WordPageNumber::Number)
            .expect("number page number");
        let mut reopened = WordDocument::from_bytes(reopened.save_bytes().expect("save"))
            .expect("reopen number footer");
        assert_eq!(reopened.footer_page_number(), Some(WordPageNumber::Number));
        reopened
            .set_footer_page_number(WordPageNumber::PageOf)
            .expect("page of page number");
        let mut reopened = WordDocument::from_bytes(reopened.save_bytes().expect("save"))
            .expect("reopen page-of footer");
        assert_eq!(reopened.footer_page_number(), Some(WordPageNumber::PageOf));
        assert!(reopened.render_page(0, 0.5).is_ok());
        reopened
            .clear_footer_page_number()
            .expect("clear page number");
        assert_eq!(reopened.footer_page_number(), None);
        let cleared = WordDocument::from_bytes(reopened.save_bytes().expect("save"))
            .expect("reopen cleared footer");
        assert_eq!(cleared.footer_page_number(), None);
        assert!(cleared.render_page(0, 0.5).is_ok());
    }

    #[test]
    fn page_number_footer_renders_per_page_context() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let headings = document.headings();
        let target = headings
            .get(1)
            .or_else(|| headings.first())
            .expect("heading")
            .index;
        document
            .set_paragraph_page_break_before(target, true)
            .expect("page break");
        document
            .set_footer_page_number(WordPageNumber::Number)
            .expect("page number");
        assert!(
            document.page_count() >= 2,
            "page break creates a second page"
        );
        let (first, width, height) = document.render_page(0, 0.5).expect("render page 1");
        let (second, _, _) = document.render_page(1, 0.5).expect("render page 2");
        let footer_strip = |pixels: &[u8], width: u32, height: u32| -> Vec<u8> {
            let row = height.saturating_sub(48) as usize;
            pixels[row * width as usize * 4..].to_vec()
        };
        assert_ne!(
            footer_strip(&first, width, height),
            footer_strip(&second, width, height),
            "footer page field changes between pages"
        );
    }

    #[test]
    fn sets_header_and_footer_text_through_the_model() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert_eq!(document.header_text(), None);
        assert_eq!(document.footer_text(), None);
        let before = document.render_page(0, 0.5).expect("render before");
        document.set_header_text("Danmo Header").expect("header");
        document.set_footer_text("Danmo Footer").expect("footer");
        assert_eq!(document.header_text().as_deref(), Some("Danmo Header"));
        assert_eq!(document.footer_text().as_deref(), Some("Danmo Footer"));
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen header/footer docx");
        assert_eq!(reopened.header_text().as_deref(), Some("Danmo Header"));
        assert_eq!(reopened.footer_text().as_deref(), Some("Danmo Footer"));
        let refs = reopened
            .text
            .model()
            .body
            .final_section_properties
            .as_ref()
            .and_then(|props| props.header_references.as_ref());
        assert!(refs.is_some_and(|refs| !refs.is_empty()));
        let after = reopened.render_page(0, 0.5).expect("render after");
        assert_ne!(before.0, after.0);
        document
            .set_header_text("Updated Header")
            .expect("update header");
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen updated header");
        assert_eq!(reopened.header_text().as_deref(), Some("Updated Header"));
    }

    #[test]
    fn inserts_image_paragraph_through_the_model() {
        const IMAGE: &[u8] = include_bytes!("../../../assets/samples/architecture.png");
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let before = document.image_count();
        document
            .insert_image_paragraph(0, false, IMAGE.to_vec(), "image/png", "架构图")
            .expect("insert image");
        assert_eq!(document.image_count(), before + 1);
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen image docx");
        assert_eq!(reopened.image_count(), before + 1);
        assert!(reopened.render_page(0, 0.5).is_ok());
        assert!(document
            .insert_image_paragraph(0, false, vec![1, 2, 3], "image/png", "")
            .is_err());
        assert!(document
            .insert_image_paragraph(0, false, IMAGE.to_vec(), "text/plain", "")
            .is_err());
    }

    #[test]
    fn styles_table_row_height_split_and_cell_margins() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let (rows, _) = document.table_dimensions(0).expect("sample table");
        assert!(rows > 0);
        assert_eq!(document.table_row_height(0, 0), None);
        assert!(!document.table_row_cant_split(0, 0));
        assert_eq!(document.table_cell_margin(0, 0, 0), None);
        let before = document.render_page(0, 0.5).expect("render before");
        document
            .set_table_row_height(0, 0, 96.0, WordRowHeightRule::Exact)
            .expect("row height");
        assert_eq!(
            document.table_row_height(0, 0),
            Some((96.0, WordRowHeightRule::Exact))
        );
        document
            .set_table_row_cant_split(0, 0, true)
            .expect("cant split");
        assert!(document.table_row_cant_split(0, 0));
        document
            .set_table_cell_margin(0, 0, 0, Some(16.0))
            .expect("margin");
        assert_eq!(document.table_cell_margin(0, 0, 0), Some(16.0));
        let after = document.render_page(0, 0.5).expect("render after");
        assert_ne!(before.0, after.0, "row height changes layout pixels");
        let mut reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen styled row");
        assert_eq!(
            reopened.table_row_height(0, 0),
            Some((96.0, WordRowHeightRule::Exact))
        );
        assert!(reopened.table_row_cant_split(0, 0));
        assert_eq!(reopened.table_cell_margin(0, 0, 0), Some(16.0));
        reopened.clear_table_row_height(0, 0).expect("clear height");
        assert_eq!(reopened.table_row_height(0, 0), None);
        reopened
            .set_table_row_cant_split(0, 0, false)
            .expect("allow split");
        assert!(!reopened.table_row_cant_split(0, 0));
        reopened
            .set_table_cell_margin(0, 0, 0, None)
            .expect("clear margin");
        assert_eq!(reopened.table_cell_margin(0, 0, 0), None);
        assert!(reopened
            .set_table_row_height(0, 0, 2.0, WordRowHeightRule::AtLeast)
            .is_err());
        assert!(reopened
            .set_table_cell_margin(0, 0, 0, Some(100.0))
            .is_err());
        assert!(reopened
            .set_table_row_height(0, 99, 24.0, WordRowHeightRule::AtLeast)
            .is_err());
        assert!(reopened.render_page(0, 0.5).is_ok());
    }

    #[test]
    fn rotates_table_cell_text_direction() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert_eq!(
            document.table_cell_text_direction(0, 0, 0),
            WordCellTextDirection::Horizontal
        );
        let before = document.render_page(0, 0.5).expect("render before");
        document
            .set_table_cell_text_direction(0, 0, 0, WordCellTextDirection::Clockwise)
            .expect("clockwise direction");
        assert_eq!(
            document.table_cell_text_direction(0, 0, 0),
            WordCellTextDirection::Clockwise
        );
        let after = document.render_page(0, 0.5).expect("render rotated");
        assert_ne!(before.0, after.0, "rotated cell text changes pixels");
        let mut reopened =
            WordDocument::from_bytes(document.save_bytes().expect("save")).expect("reopen rotated");
        assert_eq!(
            reopened.table_cell_text_direction(0, 0, 0),
            WordCellTextDirection::Clockwise
        );
        reopened
            .set_table_cell_text_direction(0, 0, 0, WordCellTextDirection::CounterClockwise)
            .expect("counter-clockwise");
        assert_eq!(
            reopened.table_cell_text_direction(0, 0, 0),
            WordCellTextDirection::CounterClockwise
        );
        assert!(reopened.render_page(0, 0.5).is_ok());
        reopened
            .set_table_cell_text_direction(0, 0, 0, WordCellTextDirection::Horizontal)
            .expect("horizontal");
        assert_eq!(
            reopened.table_cell_text_direction(0, 0, 0),
            WordCellTextDirection::Horizontal
        );
        assert!(reopened
            .set_table_cell_text_direction(0, 99, 0, WordCellTextDirection::Horizontal)
            .is_err());
    }

    #[test]
    fn toggles_right_to_left_paragraph_flow() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("paragraph")
            .index;
        assert!(!document.paragraph_bidi(index));
        document
            .set_paragraph_bidi(index, true)
            .expect("enable rtl");
        assert!(document.paragraph_bidi(index));
        let paragraph = &document.text.paragraphs()[index];
        assert_eq!(
            paragraph
                .formatting
                .as_ref()
                .and_then(|formatting| formatting.bidi),
            Some(true)
        );
        assert!(paragraph_runs(paragraph).iter().any(|run| {
            run.formatting
                .as_ref()
                .and_then(|formatting| formatting.rtl)
                == Some(true)
        }));
        let mut reopened =
            WordDocument::from_bytes(document.save_bytes().expect("save")).expect("reopen rtl");
        assert!(reopened.paragraph_bidi(index));
        assert!(reopened.render_page(0, 0.5).is_ok());
        reopened
            .set_paragraph_bidi(index, false)
            .expect("clear rtl");
        assert!(!reopened.paragraph_bidi(index));
        assert!(reopened.set_paragraph_bidi(99, true).is_err());
    }

    #[test]
    fn sets_and_clears_paragraph_font_family() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("paragraph")
            .index;
        assert_eq!(document.paragraph_font_family(index), None);
        document
            .set_paragraph_font_family(index, Some("Times New Roman"))
            .expect("set family");
        assert_eq!(
            document.paragraph_font_family(index).as_deref(),
            Some("Times New Roman")
        );
        let paragraph = &document.text.paragraphs()[index];
        let family = paragraph_runs(paragraph)
            .into_iter()
            .find_map(|run| run.formatting.as_ref()?.font_family.as_ref())
            .expect("font family");
        assert_eq!(family.ascii.as_deref(), Some("Times New Roman"));
        assert_eq!(family.east_asia.as_deref(), Some("Times New Roman"));
        assert_eq!(family.cs.as_deref(), Some("Times New Roman"));
        let mut reopened =
            WordDocument::from_bytes(document.save_bytes().expect("save")).expect("reopen family");
        assert_eq!(
            reopened.paragraph_font_family(index).as_deref(),
            Some("Times New Roman")
        );
        assert!(reopened.render_page(0, 0.5).is_ok());
        reopened
            .set_paragraph_font_family(index, None)
            .expect("clear family");
        assert_eq!(reopened.paragraph_font_family(index), None);
        assert!(reopened
            .set_paragraph_font_family(index, Some(&"x".repeat(65)))
            .is_err());
        assert!(reopened
            .set_paragraph_font_family(99, Some("Arial"))
            .is_err());
    }

    #[test]
    fn sets_character_spacing_table_cell_borders_and_justify() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("paragraph")
            .index;
        assert_eq!(document.paragraph_character_spacing(index), None);
        document
            .set_paragraph_character_spacing(index, Some(1.5))
            .expect("character spacing");
        assert_eq!(document.paragraph_character_spacing(index), Some(1.5));
        let paragraph = &document.text.paragraphs()[index];
        assert!(paragraph_runs(paragraph).iter().any(|run| {
            run.formatting
                .as_ref()
                .and_then(|formatting| formatting.spacing)
                == Some(30.0)
        }));
        document
            .format_paragraph(index, None, None, Some("both"))
            .expect("justify");
        assert_eq!(document.paragraph_alignment(index).as_deref(), Some("both"));
        let mut reopened =
            WordDocument::from_bytes(document.save_bytes().expect("save")).expect("reopen spacing");
        assert_eq!(reopened.paragraph_character_spacing(index), Some(1.5));
        assert_eq!(reopened.paragraph_alignment(index).as_deref(), Some("both"));
        reopened
            .set_paragraph_character_spacing(index, None)
            .expect("clear spacing");
        assert_eq!(reopened.paragraph_character_spacing(index), None);
        assert!(reopened
            .set_paragraph_character_spacing(index, Some(200.0))
            .is_err());
        assert_eq!(reopened.table_cell_borders(0, 0, 0), WordCellBorder::None);
        reopened
            .set_table_cell_borders(0, 0, 0, WordCellBorder::All)
            .expect("cell border");
        assert_eq!(reopened.table_cell_borders(0, 0, 0), WordCellBorder::All);
        let mut reopened = WordDocument::from_bytes(reopened.save_bytes().expect("save"))
            .expect("reopen cell border");
        assert_eq!(reopened.table_cell_borders(0, 0, 0), WordCellBorder::All);
        reopened
            .set_table_cell_borders(0, 0, 0, WordCellBorder::Bottom)
            .expect("bottom border");
        assert_eq!(reopened.table_cell_borders(0, 0, 0), WordCellBorder::Bottom);
        reopened
            .set_table_cell_borders(0, 0, 0, WordCellBorder::None)
            .expect("clear border");
        assert_eq!(reopened.table_cell_borders(0, 0, 0), WordCellBorder::None);
        assert!(reopened
            .set_table_cell_borders(0, 99, 0, WordCellBorder::All)
            .is_err());
        assert!(reopened.render_page(0, 0.5).is_ok());
    }

    #[test]
    fn tracks_multilevel_list_nesting() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("paragraph")
            .index;
        assert_eq!(document.paragraph_list_level(index), None);
        assert!(document.set_paragraph_list_level(index, 1).is_err());
        document
            .set_paragraph_list(index, Some(WordListKind::Numbered))
            .expect("numbered list");
        assert_eq!(
            document.paragraph_list_kind(index),
            Some(WordListKind::Numbered)
        );
        assert_eq!(document.paragraph_list_level(index), Some(0));
        document
            .set_paragraph_list_level(index, 2)
            .expect("level 2");
        assert_eq!(document.paragraph_list_level(index), Some(2));
        let mut reopened =
            WordDocument::from_bytes(document.save_bytes().expect("save")).expect("reopen levels");
        assert_eq!(reopened.paragraph_list_level(index), Some(2));
        assert_eq!(
            reopened.paragraph_list_kind(index),
            Some(WordListKind::Numbered)
        );
        reopened
            .set_paragraph_list(index, Some(WordListKind::Bullet))
            .expect("switch to bullets at level 2");
        assert_eq!(reopened.paragraph_list_level(index), Some(2));
        assert_eq!(
            reopened.paragraph_list_kind(index),
            Some(WordListKind::Bullet)
        );
        assert!(reopened.set_paragraph_list_level(index, 9).is_err());
        assert!(reopened.render_page(0, 0.5).is_ok());
    }

    #[test]
    fn sets_and_distributes_table_column_widths() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let before = document
            .table_column_widths(0)
            .expect("table column widths");
        assert!(before.len() >= 2);
        assert!(before.iter().all(|width| *width > 0.0));
        let total_before: f64 = before.iter().sum();
        document
            .set_table_column_width(0, 0, 90.0)
            .expect("set column width");
        let widths = document.table_column_widths(0).expect("widths");
        assert!((widths[0] - 90.0).abs() < 0.05);
        assert_eq!(widths[1], before[1]);
        let expected_total = total_before - before[0] + 90.0;
        assert!((document.table_width(0).expect("table width") - expected_total).abs() < 0.1);
        let closed = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen table widths");
        let reopened = closed.table_column_widths(0).expect("reopened widths");
        assert!((reopened[0] - 90.0).abs() < 0.05);
        assert!(closed.render_page(0, 0.5).is_ok());
        let mut document = closed;
        document
            .adjust_table_column_width(0, 0, 0, 24.0)
            .expect("widen column");
        let widened = document.table_column_widths(0).expect("widened");
        assert!((widened[0] - 114.0).abs() < 0.05);
        document
            .adjust_table_column_width(0, 0, 0, -24.0)
            .expect("narrow column");
        let narrowed = document.table_column_widths(0).expect("narrowed");
        assert!((narrowed[0] - 90.0).abs() < 0.05);
        document
            .distribute_table_columns(0)
            .expect("distribute columns");
        let widths = document.table_column_widths(0).expect("distributed");
        let first = widths[0];
        assert!(widths.iter().all(|width| (width - first).abs() < 0.05));
        assert!(document.render_page(0, 0.5).is_ok());
        assert!(document.set_table_column_width(0, 99, 60.0).is_err());
        assert!(document.set_table_column_width(0, 0, 2.0).is_err());
        assert!(document.set_table_column_width(99, 0, 60.0).is_err());
        assert!(document.adjust_table_column_width(0, 0, 99, 10.0).is_err());
    }

    #[test]
    fn aligns_tables_and_switches_table_layout() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert_eq!(document.table_alignment(0), WordTableAlignment::Left);
        assert_eq!(document.table_layout(0), WordTableLayout::Autofit);
        document
            .set_table_alignment(0, WordTableAlignment::Center)
            .expect("center table");
        assert_eq!(document.table_alignment(0), WordTableAlignment::Center);
        document
            .set_table_layout(0, WordTableLayout::Fixed)
            .expect("fixed layout");
        assert_eq!(document.table_layout(0), WordTableLayout::Fixed);
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen table layout");
        assert_eq!(reopened.table_alignment(0), WordTableAlignment::Center);
        assert_eq!(reopened.table_layout(0), WordTableLayout::Fixed);
        assert!(reopened.render_page(0, 0.5).is_ok());
        document
            .set_table_alignment(0, WordTableAlignment::Right)
            .expect("right table");
        assert_eq!(document.table_alignment(0), WordTableAlignment::Right);
        document
            .set_table_layout(0, WordTableLayout::Autofit)
            .expect("autofit table");
        assert_eq!(document.table_layout(0), WordTableLayout::Autofit);
        assert!(document
            .set_table_alignment(99, WordTableAlignment::Left)
            .is_err());
        assert!(document
            .set_table_layout(99, WordTableLayout::Fixed)
            .is_err());
    }

    #[test]
    fn sets_even_odd_page_header_and_footer() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert!(!document.even_odd_headers());
        document.set_header_text("Default Header").expect("header");
        document
            .set_even_page_header_text("Even Header")
            .expect("even header");
        document
            .set_even_page_footer_text("Even Footer")
            .expect("even footer");
        assert!(document.even_odd_headers());
        assert_eq!(document.header_text().as_deref(), Some("Default Header"));
        assert_eq!(
            document.even_page_header_text().as_deref(),
            Some("Even Header")
        );
        assert_eq!(
            document.even_page_footer_text().as_deref(),
            Some("Even Footer")
        );
        let headings = document.headings();
        let target = headings
            .get(1)
            .or_else(|| headings.first())
            .map(|heading| heading.index)
            .unwrap_or(0);
        document
            .set_paragraph_page_break_before(target, true)
            .expect("page break");
        assert!(document.page_count() >= 2);
        assert!(document.render_page(1, 0.5).is_ok());
        let mut reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen even header");
        assert!(reopened.even_odd_headers());
        assert_eq!(reopened.header_text().as_deref(), Some("Default Header"));
        assert_eq!(
            reopened.even_page_header_text().as_deref(),
            Some("Even Header")
        );
        assert_eq!(
            reopened.even_page_footer_text().as_deref(),
            Some("Even Footer")
        );
        assert!(reopened.render_page(1, 0.5).is_ok());
        reopened.set_even_odd_headers(false).expect("disable even");
        assert!(!reopened.even_odd_headers());
        let reopened = WordDocument::from_bytes(reopened.save_bytes().expect("save"))
            .expect("reopen disabled even");
        assert!(!reopened.even_odd_headers());
    }

    #[test]
    fn sets_and_clears_first_page_header_and_footer() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        assert!(!document.title_page());
        document.set_header_text("Default Header").expect("header");
        document
            .set_first_page_header_text("First Header")
            .expect("first header");
        document
            .set_first_page_footer_text("First Footer")
            .expect("first footer");
        assert!(document.title_page());
        assert_eq!(document.header_text().as_deref(), Some("Default Header"));
        assert_eq!(
            document.first_page_header_text().as_deref(),
            Some("First Header")
        );
        assert_eq!(
            document.first_page_footer_text().as_deref(),
            Some("First Footer")
        );
        let mut reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen first page header");
        assert!(reopened.title_page());
        assert_eq!(reopened.header_text().as_deref(), Some("Default Header"));
        assert_eq!(
            reopened.first_page_header_text().as_deref(),
            Some("First Header")
        );
        assert_eq!(
            reopened.first_page_footer_text().as_deref(),
            Some("First Footer")
        );
        assert!(reopened.render_page(0, 0.5).is_ok());
        reopened.set_title_page(false).expect("disable title page");
        assert!(!reopened.title_page());
        let reopened = WordDocument::from_bytes(reopened.save_bytes().expect("save"))
            .expect("reopen disabled title page");
        assert!(!reopened.title_page());
    }

    #[test]
    fn styles_table_cells_borders_and_header_rows() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let (rows, cols) = document.table_dimensions(0).expect("sample table");
        assert!(rows > 0 && cols > 0);
        document
            .set_table_cell_shading(0, 0, 0, Some("#FFEEDD"))
            .expect("shade cell");
        assert_eq!(
            document.table_cell_fill(0, 0, 0).as_deref(),
            Some("#ffeedd")
        );
        document
            .set_table_cell_vertical_align(0, 0, 0, WordCellVerticalAlign::Center)
            .expect("vertical align");
        document
            .set_table_borders(0, WordTableBorders::All)
            .expect("borders");
        document.set_table_header_row(0, true).expect("header row");
        assert!(document
            .set_table_cell_shading(0, 0, 0, Some("red"))
            .is_err());
        assert!(document
            .set_table_cell_shading(0, 99, 0, Some("#ffffff"))
            .is_err());
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen styled table");
        assert_eq!(
            reopened.table_cell_fill(0, 0, 0).as_deref(),
            Some("#ffeedd")
        );
        assert!(reopened.render_page(0, 0.5).is_ok());
        let mut cleared = reopened;
        cleared
            .set_table_cell_shading(0, 0, 0, None)
            .expect("clear shading");
        assert_eq!(cleared.table_cell_fill(0, 0, 0), None);
    }

    #[test]
    fn searches_paragraphs_and_locates_pages() {
        let document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let entries = document.paragraph_entries();
        let target = entries
            .iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("non-empty paragraph");
        let word = target
            .text
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_owned();
        assert!(!word.is_empty());
        let hits = document.search_paragraphs(&word);
        assert!(hits.contains(&target.index));
        let upper = document.search_paragraphs(&word.to_uppercase());
        assert_eq!(hits, upper);
        assert!(document.search_paragraphs("   ").is_empty());
        let index = (40..800)
            .step_by(16)
            .flat_map(|x| (40..1000).step_by(8).map(move |y| (x as f32, y as f32)))
            .find_map(|(x, y)| document.paragraph_at(0, x, y))
            .expect("paragraph under page");
        assert_eq!(document.page_of_paragraph(index), Some(0));
    }

    #[test]
    fn formats_a_range_of_runs() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        document
            .insert_paragraph(0, false, "abcdef")
            .expect("insert paragraph");
        let index = 1usize;
        document
            .format_range(
                index,
                1,
                4,
                WordRunFormat {
                    bold: Some(true),
                    italic: Some(true),
                    underline: Some(true),
                    strike: Some(true),
                    font_size: Some(18.0),
                    color: Some("#ff0000".to_owned()),
                    ..Default::default()
                },
            )
            .expect("format range");
        assert_eq!(document.paragraph_text(index).as_deref(), Some("abcdef"));
        let paragraph = &document.text.paragraphs()[index];
        let mut chars = Vec::new();
        for content in &paragraph.content {
            let betteroffice_docx::ParagraphContent::Inline(betteroffice_docx::InlineNode::Run(
                run,
            )) = content
            else {
                continue;
            };
            let formatting = run.formatting.clone().unwrap_or_default();
            for content in &run.content {
                if let betteroffice_docx::RunContent::Text { text, .. } = content {
                    for ch in text.chars() {
                        chars.push((ch, formatting.clone()));
                    }
                }
            }
        }
        let text: String = chars.iter().map(|(ch, _)| *ch).collect();
        assert_eq!(text, "abcdef");
        assert_eq!(chars.len(), 6);
        for (position, (_, formatting)) in chars.iter().enumerate() {
            let selected = (1..4).contains(&position);
            assert_eq!(
                formatting.bold,
                selected.then_some(true),
                "bold at {position}"
            );
            assert_eq!(
                formatting.italic,
                selected.then_some(true),
                "italic at {position}"
            );
            assert_eq!(
                formatting.strike,
                selected.then_some(true),
                "strike at {position}"
            );
            assert_eq!(
                formatting
                    .underline
                    .as_ref()
                    .map(|value| value.style.as_str()),
                if selected { Some("single") } else { None }
            );
            assert_eq!(
                formatting.font_size,
                if selected { Some(18.0) } else { None }
            );
        }
        assert!(document
            .format_range(index, 0, 99, WordRunFormat::default())
            .is_err());
        document
            .render_page(0, 0.5)
            .expect("render after range format");
    }

    #[test]
    fn adds_a_comment_through_the_model() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let before = document.comments().len();
        document
            .add_comment(0, "请核对标题", "Ada")
            .expect("add comment");
        let comments = document.comments().to_vec();
        assert_eq!(comments.len(), before + 1);
        assert!(comments
            .iter()
            .any(|comment| comment.text == "请核对标题" && comment.author == "Ada"));
        assert!(!document.save_bytes().expect("save").is_empty());
        document.render_page(0, 0.5).expect("render after comment");
        assert!(document.add_comment(0, "   ", "Ada").is_err());
    }

    #[test]
    fn resolves_and_deletes_comments_through_the_model() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let before = document.comments().len();
        let first = document
            .add_comment(0, "请核对标题", "Ada")
            .expect("add first")
            .to_string();
        let second = document
            .add_comment(0, "第二条批注", "Bob")
            .expect("add second")
            .to_string();
        document
            .set_comment_resolved(&first, true)
            .expect("resolve comment");
        let comments = document.comments().to_vec();
        assert_eq!(comments.len(), before + 2);
        assert!(
            comments
                .iter()
                .find(|comment| comment.id == first)
                .expect("first comment")
                .done
        );
        let mut reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen resolved");
        let comments = reopened.comments().to_vec();
        assert!(
            comments
                .iter()
                .find(|comment| comment.id == first)
                .expect("resolved comment")
                .done
        );
        reopened
            .set_comment_resolved(&first, false)
            .expect("reopen comment");
        assert!(
            !reopened
                .comments()
                .iter()
                .find(|comment| comment.id == first)
                .expect("reopened comment")
                .done
        );
        reopened.delete_comment(&first).expect("delete first");
        let comments = reopened.comments().to_vec();
        assert_eq!(comments.len(), before + 1);
        assert!(comments.iter().any(|comment| comment.id == second));
        assert!(!comments.iter().any(|comment| comment.id == first));
        let mut cleared =
            WordDocument::from_bytes(reopened.save_bytes().expect("save")).expect("reopen deleted");
        assert!(cleared
            .comments()
            .iter()
            .any(|comment| comment.id == second));
        cleared.render_page(0, 0.5).expect("render after delete");
        cleared
            .delete_comment(&second)
            .expect("delete last comment");
        assert!(cleared.comments().is_empty());
        let mut empty = WordDocument::from_bytes(cleared.save_bytes().expect("save"))
            .expect("reopen last delete");
        assert!(empty.comments().is_empty());
        assert!(empty.delete_comment("missing").is_err());
        assert!(cleared.set_comment_resolved("missing", true).is_err());
    }

    #[test]
    fn edits_and_replies_to_comments_through_the_model() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let before = document.comments().len();
        let parent = document
            .add_comment(0, "初始批注", "Ada")
            .expect("add parent")
            .to_string();
        document
            .edit_comment(&parent, "修改后的批注")
            .expect("edit comment");
        let comments = document.comments().to_vec();
        assert_eq!(
            comments
                .iter()
                .find(|comment| comment.id == parent)
                .expect("parent")
                .text,
            "修改后的批注"
        );
        let reply = document
            .reply_to_comment(&parent, "收到，稍后处理", "Bob")
            .expect("reply")
            .to_string();
        let mut reopened =
            WordDocument::from_bytes(document.save_bytes().expect("save")).expect("reopen replies");
        let comments = reopened.comments().to_vec();
        assert_eq!(comments.len(), before + 2);
        let reply_comment = comments
            .iter()
            .find(|comment| comment.id == reply)
            .expect("reply comment");
        assert_eq!(reply_comment.text, "收到，稍后处理");
        assert_eq!(reply_comment.author, "Bob");
        assert_eq!(reply_comment.parent_id.as_deref(), Some(parent.as_str()));
        assert!(reopened.edit_comment(&parent, "   ").is_err());
        assert!(reopened.edit_comment("missing", "x").is_err());
        assert!(reopened.reply_to_comment("missing", "x", "Bob").is_err());
        reopened.delete_comment(&parent).expect("delete tree");
        assert!(reopened
            .comments()
            .iter()
            .all(|comment| comment.id != parent && comment.id != reply));
        assert!(reopened.render_page(0, 0.5).is_ok());
    }

    fn tracked_document() -> WordDocument {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        {
            let model = document.text.model_mut();
            let betteroffice_docx::BlockContent::Paragraph(paragraph) = &mut model.body.content[0]
            else {
                panic!("first body block is a paragraph");
            };
            let paragraph = std::sync::Arc::make_mut(paragraph);
            let tracked: betteroffice_docx::ParagraphContent =
                serde_json::from_value(serde_json::json!({
                    "type": "insertion",
                    "info": {"id": 7.0, "author": "Ada", "date": "2026-01-01T00:00:00Z"},
                    "content": [{"type": "run", "content": [{"type": "text", "text": "NEW"}]}]
                }))
                .expect("tracked insertion");
            let tracked_del: betteroffice_docx::ParagraphContent =
                serde_json::from_value(serde_json::json!({
                    "type": "deletion",
                    "info": {"id": 8.0, "author": "Bob", "date": "2026-01-02T00:00:00Z"},
                    "content": [{"type": "run", "content": [{"type": "text", "text": "OLD"}]}]
                }))
                .expect("tracked deletion");
            paragraph.content.push(tracked);
            paragraph.content.push(tracked_del);
        }
        let bytes = document.text.save().expect("save tracked document");
        WordDocument::from_bytes(bytes).expect("reload tracked document")
    }

    #[test]
    fn resolves_tracked_revisions() {
        let mut document = tracked_document();
        let revisions = document.revisions().to_vec();
        assert_eq!(revisions.len(), 2);
        assert_eq!(revisions[0].id, "7");
        assert_eq!(revisions[0].kind, "insertion");
        assert_eq!(revisions[1].id, "8");
        assert_eq!(revisions[1].kind, "deletion");
        document
            .resolve_revision("7", true)
            .expect("accept insertion");
        assert!(document.plain_text().contains("NEW"));
        assert!(!document.plain_text().contains("OLD"));
        let remaining = document.revisions().to_vec();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, "8");
        document
            .resolve_revision("8", false)
            .expect("reject deletion");
        assert!(document.plain_text().contains("OLD"));
        assert!(document.revisions().is_empty());
        assert!(document.resolve_revision("missing", true).is_err());

        let mut rejected = tracked_document();
        rejected
            .resolve_revision("7", false)
            .expect("reject insertion");
        rejected
            .resolve_revision("8", true)
            .expect("accept deletion");
        assert!(!rejected.plain_text().contains("NEW"));
        assert!(!rejected.plain_text().contains("OLD"));
        assert!(rejected.revisions().is_empty());
    }

    #[test]
    fn merges_and_splits_table_cells() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let (rows, cols) = document.table_dimensions(0).expect("table");
        assert!(cols >= 2 && rows >= 2);
        document
            .merge_table_cells_right(0, 0, 0)
            .expect("merge right");
        let table = document.text.tables()[0];
        assert_eq!(table.rows[0].cells.len(), cols - 1);
        assert_eq!(cell_grid_span(&table.rows[0].cells[0]), 2);
        assert_eq!(document.table_dimensions(0), Some((rows, cols)));
        document
            .merge_table_cells_down(0, 1, 0)
            .expect("merge down");
        let table = document.text.tables()[0];
        assert_eq!(
            table.rows[1].cells[0]
                .formatting
                .as_ref()
                .and_then(|formatting| formatting.v_merge.as_deref()),
            Some("restart")
        );
        assert_eq!(
            table.rows[2].cells[0]
                .formatting
                .as_ref()
                .and_then(|formatting| formatting.v_merge.as_deref()),
            Some("continue")
        );
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen merged table");
        reopened.render_page(0, 0.5).expect("render merged table");
        document.split_table_cell(0, 1, 0).expect("split vertical");
        let table = document.text.tables()[0];
        assert!(table.rows[1].cells[0]
            .formatting
            .as_ref()
            .and_then(|formatting| formatting.v_merge.as_deref())
            .is_none());
        assert!(table.rows[2].cells[0]
            .formatting
            .as_ref()
            .and_then(|formatting| formatting.v_merge.as_deref())
            .is_none());
        document
            .split_table_cell(0, 0, 0)
            .expect("split horizontal");
        let table = document.text.tables()[0];
        assert_eq!(table.rows[0].cells.len(), cols);
        assert_eq!(cell_grid_span(&table.rows[0].cells[0]), 1);
        assert!(document.merge_table_cells_right(0, 0, cols - 1).is_err());
        assert!(document.split_table_cell(0, 0, 0).is_err());
        assert!(WordDocument::from_bytes(document.save_bytes().expect("save")).is_ok());
    }

    #[test]
    fn deletes_a_table_and_can_undo() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let tables = document.table_count();
        assert!(tables > 0);
        assert!(document.table_dimensions(0).is_some());
        document.delete_table(0).expect("delete table");
        assert!(document.table_dimensions(0).is_none());
        assert!(document.delete_table(99).is_err());
        document.undo().expect("undo delete");
        assert_eq!(document.table_count(), tables);
        assert!(document.table_dimensions(0).is_some());
        assert!(WordDocument::from_bytes(document.save_bytes().expect("save")).is_ok());
    }

    #[test]
    fn inserts_and_deletes_table_rows_and_columns() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let (rows, cols) = document.table_dimensions(0).expect("table");
        assert!(rows > 0 && cols > 0);
        document.insert_table_row(0, 0, false).expect("insert row");
        assert_eq!(document.table_dimensions(0), Some((rows + 1, cols)));
        document.delete_table_row(0, 1).expect("delete row");
        assert_eq!(document.table_dimensions(0), Some((rows, cols)));
        document
            .insert_table_column(0, 0, false)
            .expect("insert column");
        assert_eq!(document.table_dimensions(0), Some((rows, cols + 1)));
        document.delete_table_column(0, 1).expect("delete column");
        assert_eq!(document.table_dimensions(0), Some((rows, cols)));
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| entry.text.contains("Phase 2"))
            .expect("table paragraph")
            .index;
        let (table, row, col) = document.table_cell_of_paragraph(index).expect("table cell");
        assert_eq!(table, 0);
        assert!(row < rows && col < cols);
        assert!(
            document.table_cell_of_paragraph(0).is_none() || document.table_dimensions(1).is_none()
        );
        assert!(document.delete_table_row(99, 0).is_err());
        assert!(document.insert_table_column(0, 99, true).is_err());
    }

    #[test]
    fn heading_levels_are_detected() {
        assert_eq!(heading_level("Title"), Some(0));
        assert_eq!(heading_level("Heading1"), Some(1));
        assert_eq!(heading_level("Heading2"), Some(2));
        assert_eq!(heading_level("Normal"), None);
    }

    #[test]
    fn sets_page_orientation_and_margins() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let initial = document.page_setup();
        let (width_before, height_before) = document.page_size(0);
        document.set_page_orientation(true).expect("landscape");
        let landscape = document.page_setup();
        assert!(landscape.landscape);
        let (width_after, height_after) = document.page_size(0);
        assert!(width_after > height_after);
        assert!(width_after > width_before);
        assert!(height_after < height_before);
        document.set_page_margins(720.0).expect("narrow margins");
        let margins = document.page_setup();
        assert_eq!(margins.margin_top, 720.0);
        assert_eq!(margins.margin_left, 720.0);
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen page setup");
        assert!(reopened.page_setup().landscape);
        assert_eq!(reopened.page_setup().margin_right, 720.0);
        assert!(document.set_page_margins(-1.0).is_err());
        assert!(document.set_page_margins(100_000.0).is_err());
        assert!(document.undo().expect("undo margins"));
        assert_eq!(document.page_setup().margin_top, initial.margin_top);
        assert!(document.undo().expect("undo orientation"));
        assert!(!document.page_setup().landscape);
    }

    #[test]
    fn switches_paper_size_preserving_orientation() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        document
            .set_page_size(WordPaperSize::Letter)
            .expect("letter");
        assert_eq!(document.paper_size(), Some(WordPaperSize::Letter));
        document.set_page_size(WordPaperSize::A3).expect("a3");
        assert_eq!(document.paper_size(), Some(WordPaperSize::A3));
        let portrait = document.page_setup();
        assert!(!portrait.landscape);
        let (a3_w, a3_h) = document.page_size(0);
        assert!(a3_w < a3_h);
        document.set_page_orientation(true).expect("landscape");
        document.set_page_size(WordPaperSize::A5).expect("a5");
        assert_eq!(document.paper_size(), Some(WordPaperSize::A5));
        assert!(document.page_setup().landscape);
        let (a5_w, a5_h) = document.page_size(0);
        assert!(a5_w > a5_h);
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen paper size");
        assert_eq!(reopened.paper_size(), Some(WordPaperSize::A5));
        assert!(reopened.page_setup().landscape);
        assert!(document.render_page(0, 0.5).is_ok());
        let _ = (a3_w, a3_h);
    }

    #[test]
    fn inserts_hyperlink_paragraph() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("paragraph")
            .index;
        document
            .insert_hyperlink_paragraph(index, false, "Danmo 文档", "https://example.com/docs")
            .expect("insert hyperlink");
        let entries = document.paragraph_entries();
        assert!(entries
            .iter()
            .any(|entry| entry.text.contains("Danmo 文档")));
        assert!(document
            .insert_hyperlink_paragraph(index, false, "bad", "javascript:alert(1)")
            .is_err());
        assert!(document
            .insert_hyperlink_paragraph(index, false, "  ", "https://example.com")
            .is_err());
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen hyperlink");
        assert!(reopened
            .paragraph_entries()
            .iter()
            .any(|entry| entry.text.contains("Danmo 文档")));
        assert!(reopened.render_page(0, 0.5).is_ok());
    }

    #[test]
    fn applies_bullet_and_numbered_lists() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("paragraph")
            .index;
        assert_eq!(document.paragraph_list_kind(index), None);
        document
            .set_paragraph_list(index, Some(WordListKind::Bullet))
            .expect("bullet list");
        assert_eq!(
            document.paragraph_list_kind(index),
            Some(WordListKind::Bullet)
        );
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen bullet list");
        assert_eq!(
            reopened.paragraph_list_kind(index),
            Some(WordListKind::Bullet)
        );
        assert!(reopened.render_page(0, 0.5).is_ok());
        document
            .set_paragraph_list(index, Some(WordListKind::Numbered))
            .expect("numbered list");
        assert_eq!(
            document.paragraph_list_kind(index),
            Some(WordListKind::Numbered)
        );
        document
            .set_paragraph_list(index, None)
            .expect("clear list");
        assert_eq!(document.paragraph_list_kind(index), None);
        assert!(WordDocument::from_bytes(document.save_bytes().expect("save")).is_ok());
    }

    #[test]
    fn moves_paragraphs_and_sets_page_break() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let headings = document.headings();
        assert!(headings.len() >= 2);
        let first = headings[0].index;
        let second = headings[1].index;
        let first_text = document.paragraph_text(first).expect("first text");
        let second_text = document.paragraph_text(second).expect("second text");
        document.move_paragraph(second, true).expect("move up");
        assert_eq!(
            document.paragraph_text(first).as_deref(),
            Some(second_text.as_str())
        );
        assert_eq!(
            document.paragraph_text(second).as_deref(),
            Some(first_text.as_str())
        );
        document.move_paragraph(first, false).expect("move down");
        assert_eq!(
            document.paragraph_text(first).as_deref(),
            Some(first_text.as_str())
        );
        document
            .set_paragraph_page_break_before(first, true)
            .expect("page break on");
        let formatting = document
            .text
            .paragraphs()
            .get(first)
            .and_then(|paragraph| paragraph.formatting.clone())
            .expect("formatting");
        assert_eq!(formatting.page_break_before, Some(true));
        let reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen page break");
        let formatting = reopened
            .text
            .paragraphs()
            .get(first)
            .and_then(|paragraph| paragraph.formatting.clone())
            .expect("formatting after reopen");
        assert_eq!(formatting.page_break_before, Some(true));
        assert!(reopened.render_page(0, 0.5).is_ok());
        assert!(document.move_paragraph(999, true).is_err());
        assert!(document.move_paragraph(first, true).is_err());
        assert!(document
            .set_paragraph_page_break_before(first, false)
            .is_ok());
    }

    #[test]
    fn lists_document_headings() {
        let document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let headings = document.headings();
        assert!(headings.len() >= 3, "sample docx has headings");
        assert!(headings.iter().all(|heading| heading.level.is_some()));
        assert!(headings.iter().any(|heading| heading.text.contains("Word")));
    }

    #[test]
    fn replaces_text_in_paragraphs_and_document() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let indices: Vec<usize> = document
            .paragraph_entries()
            .into_iter()
            .filter(|entry| !entry.text.trim().is_empty())
            .map(|entry| entry.index)
            .take(2)
            .collect();
        assert!(indices.len() >= 2);
        document
            .set_paragraph_text(indices[0], "Hello hello world hello")
            .expect("seed first");
        document
            .set_paragraph_text(indices[1], "beta alpha")
            .expect("seed second");
        assert_eq!(
            document
                .replace_in_paragraph(indices[0], "hello", "HI", false)
                .expect("replace first"),
            1
        );
        assert_eq!(
            document.paragraph_text(indices[0]).as_deref(),
            Some("HI hello world hello")
        );
        assert_eq!(
            document
                .replace_in_paragraph(indices[0], "hello", "HI", true)
                .expect("replace rest"),
            2
        );
        assert_eq!(
            document.paragraph_text(indices[0]).as_deref(),
            Some("HI HI world HI")
        );
        assert_eq!(
            document.replace_all("ALPHA", "omega").expect("replace all"),
            1
        );
        assert_eq!(
            document.paragraph_text(indices[1]).as_deref(),
            Some("beta omega")
        );
        assert_eq!(document.replace_all("missing", "x").expect("no matches"), 0);
        assert!(document.replace_all("   ", "x").is_err());
        let reopened =
            WordDocument::from_bytes(document.save_bytes().expect("save")).expect("reopen");
        assert_eq!(
            reopened.paragraph_text(indices[0]).as_deref(),
            Some("HI HI world HI")
        );
        assert_eq!(
            reopened.paragraph_text(indices[1]).as_deref(),
            Some("beta omega")
        );
        document.undo().expect("undo");
        assert_eq!(
            document.paragraph_text(indices[1]).as_deref(),
            Some("beta alpha")
        );
    }

    #[test]
    fn formats_paragraph_spacing_line_height_and_indent() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("body paragraph")
            .index;
        document
            .set_paragraph_spacing(index, 12.0, 6.0)
            .expect("paragraph spacing");
        document
            .set_paragraph_line_spacing(index, 1.5)
            .expect("line spacing");
        document
            .adjust_paragraph_indent(index, 24.0)
            .expect("indent in");
        document
            .adjust_paragraph_indent(index, -12.0)
            .expect("indent out");
        let formatting = document
            .text
            .paragraphs()
            .get(index)
            .and_then(|paragraph| paragraph.formatting.clone())
            .expect("formatting");
        assert_eq!(formatting.space_before, Some(240.0));
        assert_eq!(formatting.space_after, Some(120.0));
        assert_eq!(formatting.line_spacing, Some(360.0));
        assert_eq!(formatting.line_spacing_rule.as_deref(), Some("auto"));
        assert_eq!(formatting.indent_left, Some(240.0));
        let bytes = document.save_bytes().expect("save");
        let reopened = WordDocument::from_bytes(bytes).expect("reopen");
        let formatting = reopened
            .text
            .paragraphs()
            .get(index)
            .and_then(|paragraph| paragraph.formatting.clone())
            .expect("formatting");
        assert_eq!(formatting.space_before, Some(240.0));
        assert_eq!(formatting.line_spacing, Some(360.0));
        assert_eq!(formatting.indent_left, Some(240.0));
        reopened.render_page(0, 0.5).expect("render reopened");
        assert!(document.set_paragraph_line_spacing(index, 9.0).is_err());
        assert!(document.set_paragraph_spacing(index, -1.0, 0.0).is_err());
    }

    #[test]
    fn inserts_edits_and_deletes_footnotes_and_endnotes() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("body paragraph")
            .index;
        assert!(document.notes(WordNoteKind::Footnote).is_empty());
        assert!(document.insert_footnote(index, "  ").is_err());
        let first = document
            .insert_footnote(index, "第一条脚注")
            .expect("insert footnote");
        let second = document
            .insert_footnote(index, "Second note")
            .expect("insert second footnote");
        assert_eq!(first, 1);
        assert_eq!(second, 2);
        let endnote = document
            .insert_endnote(index, "尾注内容")
            .expect("insert endnote");
        assert_eq!(endnote, 1);
        let footnotes = document.notes(WordNoteKind::Footnote);
        assert_eq!(footnotes.len(), 2);
        assert_eq!(footnotes[0].text, "第一条脚注");
        assert_eq!(footnotes[1].text, "Second note");
        let endnotes = document.notes(WordNoteKind::Endnote);
        assert_eq!(endnotes.len(), 1);
        assert_eq!(endnotes[0].text, "尾注内容");
        let reopened =
            WordDocument::from_bytes(document.save_bytes().expect("save")).expect("reopen notes");
        assert_eq!(reopened.notes(WordNoteKind::Footnote).len(), 2);
        assert_eq!(reopened.notes(WordNoteKind::Footnote)[0].text, "第一条脚注");
        assert_eq!(reopened.notes(WordNoteKind::Endnote)[0].text, "尾注内容");
        assert!(reopened.render_page(0, 0.5).is_ok());
        let mut reopened = reopened;
        reopened
            .set_note_text(WordNoteKind::Footnote, first, "修改后的脚注")
            .expect("edit note");
        assert_eq!(
            reopened.notes(WordNoteKind::Footnote)[0].text,
            "修改后的脚注"
        );
        assert!(reopened
            .set_note_text(WordNoteKind::Footnote, 99, "missing")
            .is_err());
        reopened
            .delete_note(WordNoteKind::Footnote, first)
            .expect("delete note");
        assert_eq!(reopened.notes(WordNoteKind::Footnote).len(), 1);
        reopened
            .delete_note(WordNoteKind::Endnote, endnote)
            .expect("delete endnote");
        assert!(reopened.notes(WordNoteKind::Endnote).is_empty());
        let mut reopened = WordDocument::from_bytes(reopened.save_bytes().expect("save"))
            .expect("reopen deleted notes");
        assert_eq!(reopened.notes(WordNoteKind::Footnote).len(), 1);
        assert!(reopened.notes(WordNoteKind::Endnote).is_empty());
        assert!(reopened.render_page(0, 0.5).is_ok());
        assert!(reopened.delete_note(WordNoteKind::Footnote, 99).is_err());
    }

    #[test]
    fn sets_and_clears_paragraph_tab_stops() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("body paragraph")
            .index;
        assert!(document.paragraph_tab_stops(index).is_empty());
        document
            .set_paragraph_tab_stops(
                index,
                vec![
                    WordTabStop {
                        position: 216.0,
                        alignment: WordTabAlignment::Center,
                        leader: WordTabLeader::None,
                    },
                    WordTabStop {
                        position: 72.0,
                        alignment: WordTabAlignment::Left,
                        leader: WordTabLeader::Dot,
                    },
                    WordTabStop {
                        position: 144.0,
                        alignment: WordTabAlignment::Right,
                        leader: WordTabLeader::Hyphen,
                    },
                ],
            )
            .expect("tab stops");
        let stops = document.paragraph_tab_stops(index);
        assert_eq!(stops.len(), 3);
        assert_eq!(stops[0].position, 72.0);
        assert_eq!(stops[0].leader, WordTabLeader::Dot);
        assert_eq!(stops[1].position, 144.0);
        assert_eq!(stops[1].alignment, WordTabAlignment::Right);
        assert_eq!(stops[1].leader, WordTabLeader::Hyphen);
        assert_eq!(stops[2].position, 216.0);
        assert_eq!(stops[2].alignment, WordTabAlignment::Center);
        let formatting = document
            .text
            .paragraphs()
            .get(index)
            .and_then(|paragraph| paragraph.formatting.clone())
            .expect("formatting");
        let tabs = formatting.tabs.expect("tabs");
        assert_eq!(tabs[0].position, 1_440.0);
        assert_eq!(tabs[0].alignment, "left");
        assert_eq!(tabs[0].leader.as_deref(), Some("dot"));
        assert_eq!(tabs[2].position, 4_320.0);
        let mut reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen tab stops");
        let stops = reopened.paragraph_tab_stops(index);
        assert_eq!(stops.len(), 3);
        assert_eq!(stops[0].position, 72.0);
        assert_eq!(stops[0].leader, WordTabLeader::Dot);
        assert!(reopened.render_page(0, 0.5).is_ok());
        reopened
            .set_paragraph_tab_stops(index, Vec::new())
            .expect("clear tabs");
        assert!(reopened.paragraph_tab_stops(index).is_empty());
        assert!(reopened
            .set_paragraph_tab_stops(
                index,
                vec![WordTabStop {
                    position: -1.0,
                    alignment: WordTabAlignment::Left,
                    leader: WordTabLeader::None,
                }]
            )
            .is_err());
        assert!(reopened
            .set_paragraph_tab_stops(
                index,
                vec![WordTabStop {
                    position: 800.0,
                    alignment: WordTabAlignment::Left,
                    leader: WordTabLeader::None,
                }]
            )
            .is_err());
        let too_many = vec![
            WordTabStop {
                position: 72.0,
                alignment: WordTabAlignment::Left,
                leader: WordTabLeader::None,
            };
            33
        ];
        assert!(reopened.set_paragraph_tab_stops(index, too_many).is_err());
    }

    #[test]
    fn applies_caps_hidden_text_and_lists_paragraph_styles() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("body paragraph")
            .index;
        let styles = document.paragraph_styles();
        assert!(styles.iter().any(|style| style.id == "Normal"));
        assert!(styles.iter().any(|style| style.id == "Heading1"));
        assert!(styles.iter().any(|style| style.id == "Title"));
        assert_eq!(document.paragraph_caps(index), WordCaps::Normal);
        assert!(!document.paragraph_hidden(index));
        document
            .set_paragraph_caps(index, WordCaps::SmallCaps)
            .expect("small caps");
        assert_eq!(document.paragraph_caps(index), WordCaps::SmallCaps);
        let formatting = document
            .text
            .paragraphs()
            .get(index)
            .map(|paragraph| paragraph_runs(paragraph))
            .expect("paragraph")
            .into_iter()
            .filter_map(|run| run.formatting.clone())
            .find(|formatting| formatting.small_caps == Some(true))
            .expect("small caps run formatting");
        assert_eq!(formatting.small_caps, Some(true));
        let mut reopened =
            WordDocument::from_bytes(document.save_bytes().expect("save")).expect("reopen caps");
        assert_eq!(reopened.paragraph_caps(index), WordCaps::SmallCaps);
        reopened
            .set_paragraph_caps(index, WordCaps::AllCaps)
            .expect("all caps");
        assert_eq!(reopened.paragraph_caps(index), WordCaps::AllCaps);
        reopened
            .set_paragraph_caps(index, WordCaps::Normal)
            .expect("normal caps");
        assert_eq!(reopened.paragraph_caps(index), WordCaps::Normal);
        reopened
            .set_paragraph_hidden(index, true)
            .expect("hide text");
        assert!(reopened.paragraph_hidden(index));
        let reopened =
            WordDocument::from_bytes(reopened.save_bytes().expect("save")).expect("reopen hidden");
        assert!(reopened.paragraph_hidden(index));
        assert!(reopened.render_page(0, 0.5).is_ok());
        let mut reopened = reopened;
        reopened
            .set_paragraph_hidden(index, false)
            .expect("show text");
        assert!(!reopened.paragraph_hidden(index));
        let length = reopened
            .paragraph_text(index)
            .unwrap_or_default()
            .chars()
            .count();
        reopened
            .format_range(
                index,
                0,
                length.min(1),
                WordRunFormat {
                    caps: Some(WordCaps::AllCaps),
                    hidden: Some(true),
                    ..Default::default()
                },
            )
            .expect("range effects");
        assert_eq!(reopened.paragraph_caps(index), WordCaps::AllCaps);
        assert!(reopened.paragraph_hidden(index));
    }

    #[test]
    fn sets_paragraph_indent_and_pagination_controls() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let index = document
            .paragraph_entries()
            .into_iter()
            .find(|entry| !entry.text.trim().is_empty())
            .expect("body paragraph")
            .index;
        assert_eq!(
            document.paragraph_indent(index),
            WordParagraphIndent::default()
        );
        assert!(!document.paragraph_keep_with_next(index));
        assert!(!document.paragraph_keep_lines_together(index));
        assert!(document.paragraph_widow_control(index));
        document
            .set_paragraph_indent(
                index,
                WordParagraphIndent {
                    left: 24.0,
                    right: 12.0,
                    first_line: 24.0,
                },
            )
            .expect("indent");
        assert_eq!(
            document.paragraph_indent(index),
            WordParagraphIndent {
                left: 24.0,
                right: 12.0,
                first_line: 24.0,
            }
        );
        document
            .set_paragraph_indent(
                index,
                WordParagraphIndent {
                    left: 24.0,
                    right: 12.0,
                    first_line: -12.0,
                },
            )
            .expect("hanging indent");
        let formatting = document
            .text
            .paragraphs()
            .get(index)
            .and_then(|paragraph| paragraph.formatting.clone())
            .expect("formatting");
        assert_eq!(formatting.indent_left, Some(480.0));
        assert_eq!(formatting.indent_right, Some(240.0));
        assert_eq!(formatting.indent_first_line, Some(-240.0));
        assert_eq!(formatting.hanging_indent, Some(true));
        document
            .set_paragraph_keep_with_next(index, true)
            .expect("keep next");
        document
            .set_paragraph_keep_lines_together(index, true)
            .expect("keep lines");
        document
            .set_paragraph_widow_control(index, false)
            .expect("widow");
        let mut reopened = WordDocument::from_bytes(document.save_bytes().expect("save"))
            .expect("reopen paragraph layout");
        assert_eq!(
            reopened.paragraph_indent(index),
            WordParagraphIndent {
                left: 24.0,
                right: 12.0,
                first_line: -12.0,
            }
        );
        assert!(reopened.paragraph_keep_with_next(index));
        assert!(reopened.paragraph_keep_lines_together(index));
        assert!(!reopened.paragraph_widow_control(index));
        assert!(reopened.render_page(0, 0.5).is_ok());
        reopened
            .set_paragraph_indent(index, WordParagraphIndent::default())
            .expect("clear indent");
        assert_eq!(
            reopened.paragraph_indent(index),
            WordParagraphIndent::default()
        );
        assert!(reopened
            .set_paragraph_indent(
                index,
                WordParagraphIndent {
                    left: -1.0,
                    ..Default::default()
                }
            )
            .is_err());
        assert!(reopened
            .set_paragraph_indent(
                index,
                WordParagraphIndent {
                    first_line: 500.0,
                    ..Default::default()
                }
            )
            .is_err());
    }

    #[test]
    fn undo_and_redo_restore_paragraph_edits() {
        let mut document = WordDocument::from_bytes(SAMPLE.to_vec()).expect("parse docx");
        let original = document.paragraph_text(0).expect("first paragraph");
        assert!(!document.can_undo());
        assert!(!document.can_redo());
        document
            .set_paragraph_text(0, "第一次修改")
            .expect("edit first paragraph");
        document
            .set_paragraph_text(0, "第二次修改")
            .expect("edit first paragraph again");
        assert_eq!(document.paragraph_text(0).as_deref(), Some("第二次修改"));
        assert!(document.can_undo());
        assert!(!document.can_redo());
        assert!(document.undo().expect("undo"));
        assert_eq!(document.paragraph_text(0).as_deref(), Some("第一次修改"));
        assert!(document.undo().expect("undo to original"));
        assert_eq!(
            document.paragraph_text(0).as_deref(),
            Some(original.as_str())
        );
        assert!(!document.undo().expect("no earlier history"));
        assert!(document.can_redo());
        assert!(document.redo().expect("redo"));
        assert_eq!(document.paragraph_text(0).as_deref(), Some("第一次修改"));
        assert!(document.redo().expect("redo again"));
        assert_eq!(document.paragraph_text(0).as_deref(), Some("第二次修改"));
        assert!(!document.redo().expect("no later history"));
        document
            .save_bytes()
            .and_then(|bytes| WordDocument::from_bytes(bytes).map(|_| ()))
            .expect("save and reopen after undo/redo");
    }

    #[test]
    fn view_reports_read_only_meta() {
        let view = WordView::from_bytes(SAMPLE.to_vec()).expect("view");
        assert_eq!(view.meta().kind, DocumentKind::Word);
        assert_eq!(view.meta().save_policy, SavePolicy::Editable);
        assert_eq!(view.page_count(), 1);
        let read_only = WordView::from_bytes(SAMPLE.to_vec())
            .expect("view")
            .read_only();
        assert_eq!(read_only.meta().save_policy, SavePolicy::ReadOnly);
        assert!(!read_only.meta().capabilities.edit);
    }
}
