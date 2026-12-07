//! Read-only Word (docx) surface.
//!
//! Parses paragraphs, runs (bold / italic / strike), headings, numbered items
//! and tables from `word/document.xml`. No write-back, no fields, no SmartArt:
//! this is the verified read-only capability described by the plan.

use egui::{Color32, CornerRadius, RichText, ScrollArea, Ui};
use quick_xml::events::Event;
use quick_xml::Reader;

use danmo_document_core::{
    DocumentCapabilities, DocumentKind, DocumentMeta, DocumentView, EngineSnapshot, SavePolicy,
};
use danmo_ooxml::{attr, Package};
use danmo_ui_core::Icon;
use danmo_ui_egui::{theme, Button, ControlSize, IconButton};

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

fn runs_text(runs: &[WordRun]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

pub struct WordDocument {
    blocks: Vec<WordBlock>,
    title: String,
}

impl WordDocument {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, WordError> {
        let mut package = Package::open(bytes).map_err(|error| WordError(error.to_string()))?;
        let xml = package
            .read_string("word/document.xml")
            .ok_or_else(|| WordError("缺少 word/document.xml".to_owned()))?;
        let blocks = parse_document(&xml);
        let title = blocks
            .iter()
            .find_map(|block| match block {
                WordBlock::Heading { level: 0, runs } => Some(runs_text(runs).trim().to_owned()),
                _ => None,
            })
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| "Word".to_owned());
        Ok(Self { blocks, title })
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
        self.blocks.len()
    }

    pub fn table_count(&self) -> usize {
        self.blocks
            .iter()
            .filter(|block| matches!(block, WordBlock::Table { .. }))
            .count()
    }
}

fn parse_document(xml: &str) -> Vec<WordBlock> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut blocks = Vec::new();
    let mut runs: Vec<WordRun> = Vec::new();
    let mut current_run: Option<WordRun> = None;
    let mut run_bold = false;
    let mut run_italic = false;
    let mut run_strike = false;
    let mut in_run_props = false;
    let mut style = String::new();
    let mut bullet: Option<u8> = None;

    let mut table_rows: Vec<Vec<Vec<WordRun>>> = Vec::new();
    let mut table_row: Vec<Vec<WordRun>> = Vec::new();
    let mut table_cell: Vec<WordRun> = Vec::new();
    let mut in_table = false;
    let mut in_cell = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => match element.local_name().as_ref() {
                "r" => current_run = Some(WordRun::default()),
                "rPr" => in_run_props = true,
                "b" if in_run_props => run_bold = true,
                "i" if in_run_props => run_italic = true,
                "strike" if in_run_props => run_strike = true,
                "pStyle" => {
                    style = attr(&element, "val").unwrap_or_default();
                }
                "numPr" => bullet = Some(0),
                "ilvl" if bullet.is_some() => {
                    bullet = Some(
                        attr(&element, "val")
                            .and_then(|value| value.parse().ok())
                            .unwrap_or(0),
                    );
                }
                "tbl" => {
                    in_table = true;
                    table_rows.clear();
                }
                "tr" if in_table => table_row.clear(),
                "tc" if in_table => {
                    in_cell = true;
                    table_cell.clear();
                }
                "br" | "tab" => {
                    if let Some(run) = &mut current_run {
                        run.text.push(if element.local_name().as_ref() == "tab" {
                            '\t'
                        } else {
                            '\n'
                        });
                    }
                }
                _ => {}
            },
            Ok(Event::Empty(element)) => match element.local_name().as_ref() {
                "pStyle" => style = attr(&element, "val").unwrap_or_default(),
                "numPr" => bullet = Some(0),
                "ilvl" if bullet.is_some() => {
                    bullet = Some(
                        attr(&element, "val")
                            .and_then(|value| value.parse().ok())
                            .unwrap_or(0),
                    );
                }
                "b" if in_run_props => run_bold = true,
                "i" if in_run_props => run_italic = true,
                "strike" if in_run_props => run_strike = true,
                "br" => {
                    if let Some(run) = &mut current_run {
                        run.text.push('\n');
                    }
                }
                "tab" => {
                    if let Some(run) = &mut current_run {
                        run.text.push('\t');
                    }
                }
                _ => {}
            },
            Ok(Event::End(element)) => match element.local_name().as_ref() {
                "r" => {
                    if let Some(mut run) = current_run.take() {
                        run.bold = run_bold;
                        run.italic = run_italic;
                        run.strike = run_strike;
                        if in_cell {
                            table_cell.push(run);
                        } else {
                            runs.push(run);
                        }
                    }
                    run_bold = false;
                    run_italic = false;
                    run_strike = false;
                }
                "rPr" => in_run_props = false,
                "p" => {
                    if in_cell {
                        if !runs.is_empty() {
                            if !table_cell.is_empty() {
                                table_cell.push(WordRun {
                                    text: "\n".to_owned(),
                                    ..Default::default()
                                });
                            }
                            table_cell.append(&mut runs);
                        }
                    } else if !runs.is_empty() {
                        let block = if let Some(level) = heading_level(&style) {
                            WordBlock::Heading {
                                level,
                                runs: std::mem::take(&mut runs),
                            }
                        } else {
                            WordBlock::Paragraph {
                                runs: std::mem::take(&mut runs),
                                bullet,
                            }
                        };
                        blocks.push(block);
                    }
                    style.clear();
                    bullet = None;
                }
                "tc" if in_table => {
                    if !runs.is_empty() {
                        table_cell.append(&mut runs);
                    }
                    table_row.push(std::mem::take(&mut table_cell));
                    in_cell = false;
                }
                "tr" if in_table && !table_row.is_empty() => {
                    table_rows.push(std::mem::take(&mut table_row));
                }
                "tbl" if in_table => {
                    in_table = false;
                    if !table_rows.is_empty() {
                        blocks.push(WordBlock::Table {
                            rows: std::mem::take(&mut table_rows),
                        });
                    }
                }
                _ => {}
            },
            Ok(Event::Text(value)) => {
                if let Some(run) = &mut current_run {
                    run.text.push_str(&danmo_ooxml::text(&value));
                }
            }
            Ok(Event::CData(value)) => {
                if let Some(run) = &mut current_run {
                    run.text.push_str(value.as_ref());
                }
            }
            Ok(Event::GeneralRef(reference)) => {
                if let Some(run) = &mut current_run {
                    run.text
                        .push_str(&danmo_ooxml::reference_text(reference.as_ref()));
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    blocks
}

fn heading_level(style: &str) -> Option<u8> {
    let normalized = style.to_ascii_lowercase();
    if normalized == "title" || normalized == "标题" {
        return Some(0);
    }
    let digits: String = normalized
        .chars()
        .filter(|ch| ch.is_ascii_digit())
        .collect();
    let level = digits.parse::<u8>().unwrap_or(1);
    if normalized.contains("heading") || normalized.contains("标题") {
        Some(level.clamp(1, 6))
    } else {
        None
    }
}

pub struct WordView {
    document: WordDocument,
    meta: DocumentMeta,
    zoom: f32,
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
                    edit: false,
                    save: false,
                    save_copy: false,
                    search: false,
                    selection: true,
                    export: false,
                    toc: false,
                },
                save_policy: SavePolicy::SaveCopyOnly,
                load_state: danmo_document_core::LoadState::Ready,
                source_path: None,
                dirty: false,
            },
            zoom: 1.0,
        }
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

    pub fn show(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if IconButton::new(Icon::Minus, "缩小").show(ui).clicked() {
                        self.zoom = (self.zoom - 0.1).max(0.6);
                    }
                    ui.label(
                        RichText::new(format!("{:.0}%", self.zoom * 100.0))
                            .size(12.0)
                            .monospace()
                            .color(theme.palette.label_secondary),
                    );
                    if IconButton::new(Icon::Plus, "放大").show(ui).clicked() {
                        self.zoom = (self.zoom + 0.1).min(2.0);
                    }
                    ui.separator();
                    ui.label(
                        RichText::new(format!(
                            "{} 个段落 · {} 个表格 · 只读",
                            self.document.block_count(),
                            self.document.table_count()
                        ))
                        .size(11.5)
                        .color(theme.palette.label_tertiary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Button::new("复制全文")
                            .icon(Icon::Copy)
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked()
                        {
                            ui.ctx().copy_text(self.document.plain_text());
                        }
                    });
                });
            });
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::Pos2::new(ui.min_rect().left(), ui.cursor().top() - 1.0),
                egui::Vec2::new(ui.available_width(), 1.0),
            ),
            CornerRadius::ZERO,
            theme.palette.border_hairline,
        );

        let page_width = (760.0 * self.zoom).min(ui.available_width() - 32.0);
        ScrollArea::vertical()
            .id_salt("danmo-word-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(18.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(((ui.available_width() - page_width) / 2.0).max(8.0));
                    egui::Frame::new()
                        .fill(Color32::WHITE)
                        .stroke(egui::Stroke::new(1.0, Color32::from_rgb(0xdd, 0xdd, 0xe2)))
                        .corner_radius(CornerRadius::same(3))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 8],
                            blur: 22,
                            spread: 0,
                            color: Color32::from_black_alpha(70),
                        })
                        .inner_margin(egui::Margin::same((46.0 * self.zoom).round() as i8))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(page_width - 92.0 * self.zoom);
                                render_blocks(ui, &self.document.blocks, self.zoom);
                            });
                        });
                });
                ui.add_space(48.0);
            });
    }
}

fn render_blocks(ui: &mut Ui, blocks: &[WordBlock], zoom: f32) {
    let text_color = Color32::from_rgb(0x1d, 0x1d, 0x1f);
    let secondary = Color32::from_rgb(0x5b, 0x5b, 0x60);
    for block in blocks {
        match block {
            WordBlock::Heading { level, runs } => {
                let size = match level {
                    0 => 28.0,
                    1 => 22.0,
                    2 => 18.0,
                    3 => 16.0,
                    _ => 14.5,
                } * zoom;
                if *level == 0 {
                    ui.add_space(2.0);
                } else {
                    ui.add_space(14.0 * zoom);
                }
                render_runs(ui, runs, size, text_color);
                ui.add_space(6.0 * zoom);
            }
            WordBlock::Paragraph { runs, bullet } => {
                if let Some(level) = bullet {
                    ui.horizontal_top(|ui| {
                        ui.add_space(*level as f32 * 16.0 * zoom);
                        ui.label(RichText::new("•").size(13.0 * zoom).color(secondary));
                        ui.add_space(4.0);
                        render_runs(ui, runs, 13.5 * zoom, text_color);
                    });
                } else {
                    render_runs(ui, runs, 13.5 * zoom, text_color);
                }
                ui.add_space(8.0 * zoom);
            }
            WordBlock::Table { rows } => {
                let columns = rows.iter().map(Vec::len).max().unwrap_or(1);
                egui::Frame::new()
                    .stroke(egui::Stroke::new(1.0, Color32::from_rgb(0xd0, 0xd0, 0xd5)))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        egui::Grid::new(format!("word-table-{:p}", rows))
                            .num_columns(columns)
                            .spacing([16.0, 6.0])
                            .striped(true)
                            .show(ui, |ui| {
                                for row in rows {
                                    for cell in row {
                                        render_runs(ui, cell, 12.5 * zoom, text_color);
                                    }
                                    for _ in row.len()..columns {
                                        ui.label("");
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                ui.add_space(12.0 * zoom);
            }
            WordBlock::Rule => {
                let (rect, _) = ui.allocate_exact_size(
                    egui::Vec2::new(ui.available_width(), 1.0),
                    egui::Sense::hover(),
                );
                ui.painter()
                    .rect_filled(rect, CornerRadius::ZERO, secondary);
                ui.add_space(8.0);
            }
        }
    }
}

fn render_runs(ui: &mut Ui, runs: &[WordRun], size: f32, color: Color32) {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    for run in runs {
        if run.text.is_empty() {
            continue;
        }
        let mut format = egui::TextFormat {
            font_id: egui::FontId::proportional(size),
            color,
            line_height: Some((size * 1.7).round()),
            ..Default::default()
        };
        if run.bold {
            format.color = Color32::from_rgb(0x0a, 0x0a, 0x0c);
        }
        format.italics = run.italic;
        if run.strike {
            format.strikethrough = egui::Stroke::new(1.0, color);
        }
        job.append(&run.text, 0.0, format);
    }
    ui.label(job);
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
    fn heading_levels_are_detected() {
        assert_eq!(heading_level("Title"), Some(0));
        assert_eq!(heading_level("Heading1"), Some(1));
        assert_eq!(heading_level("Heading2"), Some(2));
        assert_eq!(heading_level("Normal"), None);
    }

    #[test]
    fn view_reports_read_only_meta() {
        let view = WordView::from_bytes(SAMPLE.to_vec()).expect("view");
        assert_eq!(view.meta().kind, DocumentKind::Word);
        assert!(!view.meta().can_write_back());
    }
}
