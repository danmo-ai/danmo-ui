//! Read-only spreadsheet (xlsx) surface with a virtualized grid.
//!
//! Reads shared strings, inline strings, numbers, booleans and cached formula
//! values. Formulas are shown, not recalculated. No pivot tables, charts or
//! macros: this is the verified read-only slice.

use std::collections::BTreeMap;

use egui::{CornerRadius, RichText, Sense, Stroke, Vec2};
use quick_xml::events::Event;
use quick_xml::Reader;

use danmo_document_core::{
    DocumentCapabilities, DocumentKind, DocumentMeta, DocumentView, EngineSnapshot, SavePolicy,
};
use danmo_ooxml::{append_event_text, attr, relationship_map, resolve_target, Package};
use danmo_ui_core::{Icon, TextRole};
use danmo_ui_egui::{theme, Button, ControlSize, TabItem, Tabs};

const ROW_HEIGHT: f32 = 26.0;
const COL_WIDTH: f32 = 116.0;
const ROW_HEADER: f32 = 48.0;
const COL_HEADER: f32 = 26.0;

#[derive(Debug)]
pub struct SheetError(pub String);

impl std::fmt::Display for SheetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SheetError {}

#[derive(Clone, Debug, PartialEq)]
pub enum CellValue {
    Empty,
    Text(String),
    Number(f64),
    Bool(bool),
    Formula {
        formula: String,
        cached: Option<f64>,
    },
}

impl CellValue {
    pub fn display(&self) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Text(text) => text.clone(),
            Self::Number(number) => format_number(*number),
            Self::Bool(value) => {
                if *value {
                    "TRUE".into()
                } else {
                    "FALSE".into()
                }
            }
            Self::Formula { formula, cached } => match cached {
                Some(value) => format!("={formula} → {}", format_number(*value)),
                None => format!("={formula}"),
            },
        }
    }

    pub fn formula(&self) -> Option<&str> {
        match self {
            Self::Formula { formula, .. } => Some(formula),
            _ => None,
        }
    }
}

fn format_number(value: f64) -> String {
    if value.fract().abs() < f64::EPSILON {
        format!("{value:.0}")
    } else {
        format!("{value:.4}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub name: String,
    rows: BTreeMap<u32, BTreeMap<u32, CellValue>>,
    pub max_row: u32,
    pub max_col: u32,
}

impl Sheet {
    pub fn cell(&self, row: u32, col: u32) -> &CellValue {
        self.rows
            .get(&row)
            .and_then(|cells| cells.get(&col))
            .unwrap_or(&CellValue::Empty)
    }

    pub fn used_cells(&self) -> usize {
        self.rows.values().map(|row| row.len()).sum()
    }

    pub fn plain_text(&self) -> String {
        self.rows
            .values()
            .map(|row| {
                row.values()
                    .map(CellValue::display)
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Clone, Debug, Default)]
pub struct Workbook {
    pub sheets: Vec<Sheet>,
    pub title: String,
}

impl Workbook {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, SheetError> {
        let mut package = Package::open(bytes).map_err(|error| SheetError(error.to_string()))?;
        let workbook_xml = package
            .read_string("xl/workbook.xml")
            .ok_or_else(|| SheetError("缺少 xl/workbook.xml".to_owned()))?;
        let rels = package.read_string("xl/_rels/workbook.xml.rels");
        let relationships = danmo_ooxml::parse_relationships(rels.as_deref());
        let target_map = relationship_map(&relationships);

        let shared = package
            .read_string("xl/sharedStrings.xml")
            .map(|xml| parse_shared_strings(&xml))
            .unwrap_or_default();

        let sheet_entries = parse_workbook_sheets(&workbook_xml);
        let mut sheets = Vec::with_capacity(sheet_entries.len());
        for (name, relationship_id) in sheet_entries {
            let Some(target) = target_map.get(&relationship_id) else {
                continue;
            };
            let part = resolve_target("xl/workbook.xml", target);
            let Some(xml) = package.read_string(&part) else {
                continue;
            };
            sheets.push(parse_sheet(&name, &xml, &shared));
        }

        if sheets.is_empty() {
            sheets.push(Sheet {
                name: "Sheet1".to_owned(),
                ..Default::default()
            });
        }
        Ok(Self {
            sheets,
            title: "Workbook".to_owned(),
        })
    }

    pub fn sheet_count(&self) -> usize {
        self.sheets.len()
    }

    pub fn sheet(&self, index: usize) -> Option<&Sheet> {
        self.sheets.get(index)
    }
}

fn parse_workbook_sheets(xml: &str) -> Vec<(String, String)> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut sheets = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element))
                if element.local_name().as_ref() == "sheet" =>
            {
                let name = attr(&element, "name").unwrap_or_default();
                let id = attr(&element, "id").unwrap_or_default();
                sheets.push((name, id));
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    sheets
}

fn parse_shared_strings(xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut strings = Vec::new();
    let mut current = String::new();
    let mut in_si = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) if element.local_name().as_ref() == "si" => {
                current.clear();
                in_si = true;
            }
            Ok(Event::End(element)) if element.local_name().as_ref() == "si" => {
                strings.push(std::mem::take(&mut current));
                in_si = false;
            }
            Ok(event) if in_si => {
                append_event_text(&mut current, &event);
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    strings
}

fn parse_sheet(name: &str, xml: &str, shared: &[String]) -> Sheet {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut sheet = Sheet {
        name: name.to_owned(),
        ..Default::default()
    };
    let mut cell_ref = String::new();
    let mut cell_type = String::new();
    let mut cell_formula = String::new();
    let mut cell_value = String::new();
    let mut in_cell = false;
    let mut in_value = false;
    let mut in_formula = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => match element.local_name().as_ref() {
                "c" => {
                    cell_ref = attr(&element, "r").unwrap_or_default();
                    cell_type = attr(&element, "t").unwrap_or_default();
                    cell_formula.clear();
                    cell_value.clear();
                    in_cell = true;
                }
                "v" => in_value = true,
                "f" => in_formula = true,
                _ => {}
            },
            Ok(Event::End(element)) => match element.local_name().as_ref() {
                "v" => in_value = false,
                "f" => in_formula = false,
                "c" if in_cell => {
                    if let Some((row, col)) = parse_cell_ref(&cell_ref) {
                        let value = match cell_type.as_str() {
                            "s" => shared
                                .get(cell_value.parse::<usize>().unwrap_or(usize::MAX))
                                .cloned()
                                .map(CellValue::Text)
                                .unwrap_or(CellValue::Empty),
                            "inlineStr" | "str" => {
                                if cell_value.is_empty() {
                                    CellValue::Empty
                                } else {
                                    CellValue::Text(cell_value.clone())
                                }
                            }
                            "b" => CellValue::Bool(cell_value.trim() == "1"),
                            _ => {
                                let number = cell_value.trim().parse::<f64>().ok();
                                if !cell_formula.is_empty() {
                                    CellValue::Formula {
                                        formula: cell_formula.clone(),
                                        cached: number,
                                    }
                                } else {
                                    number.map(CellValue::Number).unwrap_or(CellValue::Empty)
                                }
                            }
                        };
                        sheet.rows.entry(row).or_default().insert(col, value);
                        sheet.max_row = sheet.max_row.max(row + 1);
                        sheet.max_col = sheet.max_col.max(col + 1);
                    }
                    in_cell = false;
                }
                _ => {}
            },
            Ok(event) if in_cell => {
                if in_value {
                    append_event_text(&mut cell_value, &event);
                } else if in_formula {
                    append_event_text(&mut cell_formula, &event);
                } else if cell_type == "inlineStr" {
                    append_event_text(&mut cell_value, &event);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    sheet
}

fn parse_cell_ref(reference: &str) -> Option<(u32, u32)> {
    let mut column = 0u32;
    let mut row = 0u32;
    let mut has_column = false;
    for ch in reference.chars() {
        if ch.is_ascii_alphabetic() {
            column = column * 26 + (ch.to_ascii_uppercase() as u32 - 'A' as u32 + 1);
            has_column = true;
        } else if ch.is_ascii_digit() {
            row = row * 10 + (ch as u32 - '0' as u32);
        }
    }
    if has_column && row > 0 {
        Some((row - 1, column - 1))
    } else {
        None
    }
}

pub struct SheetView {
    workbook: Workbook,
    meta: DocumentMeta,
    active_sheet: usize,
    selected: (u32, u32),
    scroll_to: Option<(u32, u32)>,
}

impl SheetView {
    pub fn new(workbook: Workbook) -> Self {
        Self {
            meta: DocumentMeta {
                id: danmo_document_core::DocumentId::new(workbook.title.clone()),
                title: workbook.title.clone(),
                kind: DocumentKind::Sheet,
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
            workbook,
            active_sheet: 0,
            selected: (0, 0),
            scroll_to: None,
        }
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, SheetError> {
        Ok(Self::new(Workbook::from_bytes(bytes)?))
    }

    pub fn workbook(&self) -> &Workbook {
        &self.workbook
    }

    pub fn active_sheet(&self) -> usize {
        self.active_sheet
    }

    pub fn selected_cell(&self) -> (u32, u32) {
        self.selected
    }

    pub fn selected_value(&self) -> CellValue {
        self.workbook
            .sheet(self.active_sheet)
            .map(|sheet| sheet.cell(self.selected.0, self.selected.1).clone())
            .unwrap_or(CellValue::Empty)
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let items: Vec<TabItem> = self
                        .workbook
                        .sheets
                        .iter()
                        .map(|sheet| TabItem::new(sheet.name.as_str()))
                        .collect();
                    let mut active = self.active_sheet;
                    if Tabs::new("sheet-tabs", &mut active, &items)
                        .show(ui)
                        .changed()
                    {
                        self.active_sheet =
                            active.min(self.workbook.sheet_count().saturating_sub(1));
                        self.selected = (0, 0);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Button::new("复制单元格")
                            .icon(Icon::Copy)
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked()
                        {
                            let value = self.selected_value();
                            if !matches!(value, CellValue::Empty) {
                                ui.ctx().copy_text(value.display());
                            }
                        }
                    });
                });
            });

        let cell_ref = format_cell_ref(self.selected.0, self.selected.1);
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(cell_ref)
                            .size(11.5)
                            .monospace()
                            .color(theme.palette.label_secondary),
                    );
                    ui.separator();
                    let value = self.selected_value();
                    let display = value
                        .formula()
                        .map(|formula| format!("={formula}"))
                        .unwrap_or_else(|| value.display());
                    ui.label(
                        RichText::new(display)
                            .size(11.5)
                            .color(theme.palette.label_tertiary),
                    );
                });
            });

        let sheet = match self.workbook.sheets.get(self.active_sheet) {
            Some(sheet) => sheet,
            None => return,
        };
        let max_row = sheet.max_row.max(1);
        let max_col = sheet.max_col.max(1);
        let content_w = ROW_HEADER + max_col as f32 * COL_WIDTH + 12.0;
        let content_h = COL_HEADER + max_row as f32 * ROW_HEIGHT + 12.0;

        let mut clicked = None;
        egui::ScrollArea::both()
            .id_salt("sheet-grid")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(content_w.max(ui.available_width()), content_h),
                    Sense::click_and_drag(),
                );
                let painter = ui.painter().with_clip_rect(ui.clip_rect());
                painter.rect_filled(rect, CornerRadius::ZERO, theme.palette.bg_page);

                let first_col = ((viewport.min.x - ROW_HEADER).max(0.0) / COL_WIDTH).floor() as u32;
                let last_col = ((viewport.max.x - ROW_HEADER).max(0.0) / COL_WIDTH).ceil() as u32;
                let first_row =
                    ((viewport.min.y - COL_HEADER).max(0.0) / ROW_HEIGHT).floor() as u32;
                let last_row = ((viewport.max.y - COL_HEADER).max(0.0) / ROW_HEIGHT).ceil() as u32;

                painter.rect_filled(
                    egui::Rect::from_min_size(rect.min, Vec2::new(ROW_HEADER, content_h)),
                    CornerRadius::ZERO,
                    theme.palette.bg_base,
                );
                painter.rect_filled(
                    egui::Rect::from_min_size(rect.min, Vec2::new(content_w, COL_HEADER)),
                    CornerRadius::ZERO,
                    theme.palette.bg_base,
                );

                for col in first_col..=last_col.min(max_col) {
                    let x = rect.left() + ROW_HEADER + col as f32 * COL_WIDTH;
                    let header = egui::Rect::from_min_size(
                        egui::Pos2::new(x, rect.top()),
                        Vec2::new(COL_WIDTH, COL_HEADER),
                    );
                    painter.rect_filled(header, CornerRadius::ZERO, theme.palette.fill_secondary);
                    let label = painter.layout_no_wrap(
                        column_label(col),
                        theme.font_id(TextRole::Caption),
                        theme.palette.label_tertiary,
                    );
                    painter.galley(
                        egui::Pos2::new(
                            header.center().x - label.size().x / 2.0,
                            header.center().y - label.size().y / 2.0,
                        ),
                        label,
                        theme.palette.label_tertiary,
                    );
                }
                for row in first_row..=last_row.min(max_row) {
                    let y = rect.top() + COL_HEADER + row as f32 * ROW_HEIGHT;
                    let header = egui::Rect::from_min_size(
                        egui::Pos2::new(rect.left(), y),
                        Vec2::new(ROW_HEADER, ROW_HEIGHT),
                    );
                    painter.rect_filled(header, CornerRadius::ZERO, theme.palette.bg_base);
                    let label = painter.layout_no_wrap(
                        (row + 1).to_string(),
                        theme.font_id(TextRole::Caption),
                        theme.palette.label_tertiary,
                    );
                    painter.galley(
                        egui::Pos2::new(
                            header.right() - 8.0 - label.size().x,
                            header.center().y - label.size().y / 2.0,
                        ),
                        label,
                        theme.palette.label_tertiary,
                    );
                }

                for row in first_row..last_row.min(max_row) {
                    for col in first_col..last_col.min(max_col) {
                        let x = rect.left() + ROW_HEADER + col as f32 * COL_WIDTH;
                        let y = rect.top() + COL_HEADER + row as f32 * ROW_HEIGHT;
                        let cell_rect = egui::Rect::from_min_size(
                            egui::Pos2::new(x, y),
                            Vec2::new(COL_WIDTH, ROW_HEIGHT),
                        );
                        let selected = self.selected == (row, col);
                        if selected {
                            painter.rect_filled(
                                cell_rect,
                                CornerRadius::ZERO,
                                theme.palette.accent_tint,
                            );
                            painter.rect_stroke(
                                cell_rect,
                                CornerRadius::ZERO,
                                Stroke::new(1.5, theme.palette.accent),
                                egui::StrokeKind::Inside,
                            );
                        } else if row % 2 == 1 {
                            painter.rect_filled(
                                cell_rect,
                                CornerRadius::ZERO,
                                theme.palette.surface_inset,
                            );
                        }
                        painter.line_segment(
                            [cell_rect.left_top(), cell_rect.left_bottom()],
                            Stroke::new(1.0, theme.palette.border_hairline),
                        );
                        painter.line_segment(
                            [cell_rect.left_top(), cell_rect.right_top()],
                            Stroke::new(1.0, theme.palette.border_hairline),
                        );
                        let value = sheet.cell(row, col);
                        if !matches!(value, CellValue::Empty) {
                            let galley = painter.layout_no_wrap(
                                truncate(&value.display(), 22),
                                theme.font_id(TextRole::Caption),
                                theme.palette.label_secondary,
                            );
                            let clip =
                                painter.with_clip_rect(cell_rect.shrink2(Vec2::new(4.0, 2.0)));
                            clip.galley(
                                egui::Pos2::new(
                                    cell_rect.left() + 5.0,
                                    cell_rect.center().y - galley.size().y / 2.0,
                                ),
                                galley,
                                theme.palette.label_secondary,
                            );
                        }
                    }
                }

                if response.clicked() || response.drag_started() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if pos.x > rect.left() + ROW_HEADER && pos.y > rect.top() + COL_HEADER {
                            let col =
                                ((pos.x - rect.left() - ROW_HEADER) / COL_WIDTH).floor() as u32;
                            let row =
                                ((pos.y - rect.top() - COL_HEADER) / ROW_HEIGHT).floor() as u32;
                            self.selected = (
                                row.min(max_row.saturating_sub(1)),
                                col.min(max_col.saturating_sub(1)),
                            );
                            clicked = Some(self.selected);
                        }
                    }
                }

                if response.hovered() {
                    if ui.input(|input| input.key_pressed(egui::Key::ArrowDown)) {
                        self.selected.0 = (self.selected.0 + 1).min(max_row.saturating_sub(1));
                        clicked = Some(self.selected);
                    }
                    if ui.input(|input| input.key_pressed(egui::Key::ArrowUp)) {
                        self.selected.0 = self.selected.0.saturating_sub(1);
                        clicked = Some(self.selected);
                    }
                    if ui.input(|input| input.key_pressed(egui::Key::ArrowRight)) {
                        self.selected.1 = (self.selected.1 + 1).min(max_col.saturating_sub(1));
                        clicked = Some(self.selected);
                    }
                    if ui.input(|input| input.key_pressed(egui::Key::ArrowLeft)) {
                        self.selected.1 = self.selected.1.saturating_sub(1);
                        clicked = Some(self.selected);
                    }
                }

                if let Some((row, col)) = self.scroll_to.take() {
                    let rect = egui::Rect::from_min_size(
                        egui::Pos2::new(
                            rect.left() + ROW_HEADER + col as f32 * COL_WIDTH,
                            rect.top() + COL_HEADER + row as f32 * ROW_HEIGHT,
                        ),
                        Vec2::new(COL_WIDTH, ROW_HEIGHT),
                    );
                    ui.scroll_to_rect(rect, Some(egui::Align::Center));
                }
            });

        if clicked.is_some() {
            ui.ctx().request_repaint();
        }
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        let mut truncated: String = text.chars().take(max.saturating_sub(1)).collect();
        truncated.push('…');
        truncated
    }
}

pub fn column_label(mut index: u32) -> String {
    let mut label = String::new();
    index += 1;
    while index > 0 {
        let remainder = ((index - 1) % 26) as u8;
        label.insert(0, (b'A' + remainder) as char);
        index = (index - 1) / 26;
    }
    label
}

pub fn format_cell_ref(row: u32, col: u32) -> String {
    format!("{}{}", column_label(col), row + 1)
}

impl DocumentView for SheetView {
    fn meta(&self) -> &DocumentMeta {
        &self.meta
    }

    fn snapshot(&self) -> Option<EngineSnapshot> {
        None
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        SheetView::show(self, ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.xlsx");

    #[test]
    fn parses_sheets_and_cells() {
        let workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        assert_eq!(workbook.sheet_count(), 2);
        let overview = workbook.sheet(0).expect("sheet");
        assert_eq!(overview.name, "模型概览");
        assert_eq!(overview.cell(2, 0).display(), "claude-sonnet-4.6");
        assert_eq!(overview.cell(3, 1).display(), "400K");
        assert!(overview.cell(5, 1).formula().is_some());
    }

    #[test]
    fn column_labels_work() {
        assert_eq!(column_label(0), "A");
        assert_eq!(column_label(25), "Z");
        assert_eq!(column_label(26), "AA");
        assert_eq!(format_cell_ref(2, 1), "B3");
    }

    #[test]
    fn cell_refs_parse() {
        assert_eq!(parse_cell_ref("A1"), Some((0, 0)));
        assert_eq!(parse_cell_ref("AA10"), Some((9, 26)));
        assert_eq!(parse_cell_ref("bad"), None);
    }

    #[test]
    fn view_meta_is_copy_only() {
        let view = SheetView::from_bytes(SAMPLE.to_vec()).expect("view");
        assert_eq!(view.meta().save_policy, SavePolicy::SaveCopyOnly);
        assert!(!view.meta().can_write_back());
    }
}
