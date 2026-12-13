//! Read-only spreadsheet (xlsx) surface backed by BetterOffice's XLSX engine.
//!
//! BetterOffice opens the workbook, recalculates formulas and owns cell geometry
//! (column widths, row heights, merges); this crate draws a virtualized native
//! grid over that geometry and edits cells through the engine's own edit API.
//! Nothing is written to disk unless the host asks for `save_bytes`.

use std::collections::BTreeMap;

use egui::{Color32, CornerRadius, RichText, Sense, Stroke, Vec2};

use betteroffice_xlsx::{
    BorderLineStyle, BorderPatch, BorderPreset, CalculationOptions, CellRange,
    CellRef as EngineCellRef, HorizontalAlignment, NumberFormatMutation, Op, SheetId, StylePatch,
    XlsxAnchor, XlsxExportOptions, XlsxExportValue,
};

use danmo_document_core::{
    DocumentCapabilities, DocumentKind, DocumentMeta, DocumentView, EngineSnapshot, SavePolicy,
};
use danmo_ui_core::{Icon, TextRole, Theme};
use danmo_ui_egui::{
    menu_item, ribbon_action, ribbon_divider, ribbon_group, ribbon_toggle, theme, MenuButton,
    TabItem, Tabs,
};

const ROW_HEADER: f32 = 48.0;
const COL_HEADER: f32 = 26.0;
const DEFAULT_COL_WIDTH: f32 = 64.0;
const MIN_GRID_ROWS: u32 = 24;
const MIN_GRID_COLS: u32 = 10;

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

/// A sheet's cells and the geometry the engine gave them.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub name: String,
    pub index: u32,
    rows: BTreeMap<u32, BTreeMap<u32, CellValue>>,
    /// The engine's formatting of each value, e.g. a date or a percentage.
    text: BTreeMap<u32, BTreeMap<u32, String>>,
    /// Used bounds, exclusive.
    pub max_row: u32,
    pub max_col: u32,
    /// Merged spans as (top row, left column, bottom row, right column), inclusive.
    pub merges: Vec<(u32, u32, u32, u32)>,
    /// Rows and columns pinned by the sheet's freeze pane.
    pub frozen_rows: u32,
    pub frozen_cols: u32,
}

impl Sheet {
    pub fn cell(&self, row: u32, col: u32) -> &CellValue {
        self.rows
            .get(&row)
            .and_then(|cells| cells.get(&col))
            .unwrap_or(&CellValue::Empty)
    }

    /// What the engine would show for the cell, before clipping.
    pub fn cell_text(&self, row: u32, col: u32) -> String {
        self.text
            .get(&row)
            .and_then(|cells| cells.get(&col))
            .cloned()
            .unwrap_or_else(|| self.cell(row, col).display())
    }

    pub fn used_cells(&self) -> usize {
        self.rows.values().map(|row| row.len()).sum()
    }

    /// Every non-empty cell's address, in row-major order.
    pub fn used_cell_addresses(&self) -> Vec<(u32, u32)> {
        self.rows
            .iter()
            .flat_map(|(row, cells)| cells.keys().map(move |col| (*row, *col)))
            .collect()
    }

    /// The merged span containing the cell, when it is one.
    pub fn merge_at(&self, row: u32, col: u32) -> Option<(u32, u32, u32, u32)> {
        self.merges
            .iter()
            .copied()
            .find(|(top, left, bottom, right)| {
                row >= *top && row <= *bottom && col >= *left && col <= *right
            })
    }

    pub fn plain_text(&self) -> String {
        self.rows
            .iter()
            .map(|(row, cells)| {
                cells
                    .keys()
                    .map(|col| self.cell_text(*row, *col))
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A loaded workbook: BetterOffice's engine plus the cells for drawing.
pub struct Workbook {
    pub sheets: Vec<Sheet>,
    pub title: String,
    engine: betteroffice_xlsx::Workbook,
    dirty: bool,
}

impl Workbook {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, SheetError> {
        let engine =
            betteroffice_xlsx::Workbook::open_recalculated(&bytes, CalculationOptions::default())
                .map_err(|error| SheetError(error.to_string()))?;
        let mut workbook = Self {
            sheets: Vec::new(),
            title: String::new(),
            engine,
            dirty: false,
        };
        workbook.reload()?;
        workbook.title = workbook
            .sheets
            .first()
            .map(|sheet| sheet.name.clone())
            .unwrap_or_else(|| "Workbook".to_owned());
        Ok(workbook)
    }

    /// Re-read every sheet's cells from the engine, after an edit or a history step.
    fn reload(&mut self) -> Result<(), SheetError> {
        let export = self
            .engine
            .export_structured(&XlsxExportOptions::default())
            .map_err(|error| SheetError(error.to_string()))?
            .map_err(|refusal| SheetError(format!("无法导出工作簿：{refusal:?}")))?;

        let mut sheets = Vec::with_capacity(export.content.sheets.len());
        for (index, exported) in export.content.sheets.iter().enumerate() {
            let name = match &exported.anchor {
                XlsxAnchor::Sheet { sheet } => sheet.name.clone(),
                _ => String::new(),
            };
            let mut sheet = Sheet {
                name,
                index: index as u32,
                merges: exported
                    .merges
                    .iter()
                    .filter_map(|merge| match &merge.anchor {
                        XlsxAnchor::Cell { a1, .. } | XlsxAnchor::Range { a1, .. } => {
                            parse_range(a1)
                        }
                        _ => None,
                    })
                    .collect(),
                ..Default::default()
            };
            for cell in &exported.cells {
                let a1 = match &cell.anchor {
                    XlsxAnchor::Cell { a1, .. } => a1.as_str(),
                    _ => continue,
                };
                let Some((row, col)) = parse_cell_ref(a1) else {
                    continue;
                };
                let value = cell_value(cell);
                if matches!(value, CellValue::Empty) {
                    continue;
                }
                sheet.rows.entry(row).or_default().insert(col, value);
                sheet
                    .text
                    .entry(row)
                    .or_default()
                    .insert(col, cell.display_text.clone());
                sheet.max_row = sheet.max_row.max(row + 1);
                sheet.max_col = sheet.max_col.max(col + 1);
            }
            if let Ok(info) = self.engine.sheet_info_for(SheetId(index as u32)) {
                sheet.frozen_rows = info.frozen_rows;
                sheet.frozen_cols = info.frozen_cols;
            }
            sheets.push(sheet);
        }

        if sheets.is_empty() {
            sheets.push(Sheet {
                name: "Sheet1".to_owned(),
                ..Default::default()
            });
        }
        self.sheets = sheets;
        Ok(())
    }

    pub fn sheet_count(&self) -> usize {
        self.sheets.len()
    }

    pub fn sheet(&self, index: usize) -> Option<&Sheet> {
        self.sheets.get(index)
    }

    /// The cell's rectangle in content pixels (before the headers), from the
    /// engine's column widths and row heights.
    pub fn cell_rect(&self, sheet: usize, row: u32, col: u32) -> Option<(f32, f32, f32, f32)> {
        let sheet_id = SheetId(u32::try_from(sheet).ok()?);
        let rect = self
            .engine
            .cell_rect(sheet_id, EngineCellRef::new(row, col))
            .ok()?;
        Some((rect.x, rect.y, rect.w, rect.h))
    }

    /// The column a content x falls in, by the engine's geometry.
    pub fn column_at(&self, sheet: usize, x: f32) -> u32 {
        let max = self
            .sheets
            .get(sheet)
            .map_or(MIN_GRID_COLS, |sheet| sheet.max_col.max(MIN_GRID_COLS));
        self.search(sheet, x, max, true)
    }

    /// The row a content y falls in, by the engine's geometry.
    pub fn row_at(&self, sheet: usize, y: f32) -> u32 {
        let max = self
            .sheets
            .get(sheet)
            .map_or(MIN_GRID_ROWS, |sheet| sheet.max_row.max(MIN_GRID_ROWS));
        self.search(sheet, y, max, false)
    }

    fn search(&self, sheet: usize, value: f32, max: u32, column: bool) -> u32 {
        if max == 0 {
            return 0;
        }
        let last = max.saturating_sub(1);
        let (mut low, mut high) = (0u32, last);
        while low < high {
            let mid = low + (high - low).div_ceil(2);
            let start = if column {
                self.cell_rect(sheet, 0, mid).map(|rect| rect.0)
            } else {
                self.cell_rect(sheet, mid, 0).map(|rect| rect.1)
            };
            match start {
                Some(start) if start <= value => low = mid,
                _ => high = mid.saturating_sub(1),
            }
        }
        low
    }

    /// The cell as entered, formula source included: what an editor starts from.
    pub fn cell_input(&self, sheet: usize, row: u32, col: u32) -> String {
        let sheet_id = SheetId(sheet as u32);
        match self.engine.cell(sheet_id, EngineCellRef::new(row, col)) {
            Ok(cell) => cell.input,
            Err(_) => String::new(),
        }
    }

    /// Apply an entered cell value through the engine and refresh the cells.
    pub fn edit_cell(
        &mut self,
        sheet: usize,
        row: u32,
        col: u32,
        input: &str,
    ) -> Result<(), SheetError> {
        self.engine
            .edit_cell(
                SheetId(sheet as u32),
                EngineCellRef::new(row, col),
                input,
                CalculationOptions::default(),
            )
            .map_err(|error| SheetError(error.to_string()))?;
        self.dirty = true;
        self.reload()
    }

    /// What the selected range's first cell says about its formatting.
    pub fn formatting(
        &self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
    ) -> Option<betteroffice_xlsx::SelectionFormatting> {
        self.engine
            .selection_formatting(SheetId(sheet as u32), Self::range(top, left, bottom, right))
            .ok()
    }

    /// Apply a style patch to a whole rectangle.
    pub fn patch_style_range(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
        patch: StylePatch,
    ) -> Result<(), SheetError> {
        self.engine
            .patch_range_style(
                SheetId(sheet as u32),
                Self::range(top, left, bottom, right),
                patch,
                CalculationOptions::default(),
            )
            .map_err(|error| SheetError(error.to_string()))?;
        self.dirty = true;
        self.reload()
    }

    /// Apply a style patch to one cell.
    pub fn patch_style(
        &mut self,
        sheet: usize,
        row: u32,
        col: u32,
        patch: StylePatch,
    ) -> Result<(), SheetError> {
        let range = CellRange::new(EngineCellRef::new(row, col), EngineCellRef::new(row, col));
        self.engine
            .patch_range_style(
                SheetId(sheet as u32),
                range,
                patch,
                CalculationOptions::default(),
            )
            .map_err(|error| SheetError(error.to_string()))?;
        self.dirty = true;
        self.reload()
    }

    /// Apply a number format to one cell.
    pub fn set_number_format(
        &mut self,
        sheet: usize,
        row: u32,
        col: u32,
        format: NumberFormatMutation,
    ) -> Result<(), SheetError> {
        let range = CellRange::new(EngineCellRef::new(row, col), EngineCellRef::new(row, col));
        self.engine
            .set_range_number_format(
                SheetId(sheet as u32),
                range,
                format,
                CalculationOptions::default(),
            )
            .map_err(|error| SheetError(error.to_string()))?;
        self.dirty = true;
        self.reload()
    }

    /// Apply a number format to a whole rectangle.
    pub fn set_number_format_range(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
        format: NumberFormatMutation,
    ) -> Result<(), SheetError> {
        self.engine
            .set_range_number_format(
                SheetId(sheet as u32),
                Self::range(top, left, bottom, right),
                format,
                CalculationOptions::default(),
            )
            .map_err(|error| SheetError(error.to_string()))?;
        self.dirty = true;
        self.reload()
    }

    /// Write several cells as one engine edit (one undo step).
    pub fn edit_cells(
        &mut self,
        sheet: usize,
        cells: &[(u32, u32, String)],
    ) -> Result<(), SheetError> {
        if cells.is_empty() {
            return Ok(());
        }
        let edits: Vec<betteroffice_xlsx::CellInput> = cells
            .iter()
            .map(|(row, col, input)| betteroffice_xlsx::CellInput {
                cell: EngineCellRef::new(*row, *col),
                input: input.clone(),
            })
            .collect();
        self.engine
            .edit_cells(SheetId(sheet as u32), &edits, CalculationOptions::default())
            .map_err(|error| SheetError(error.to_string()))?;
        self.dirty = true;
        self.reload()
    }

    /// Clear every cell in a rectangle.
    pub fn clear_cells(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
    ) -> Result<(), SheetError> {
        let mut cells = Vec::new();
        for row in top..=bottom {
            for col in left..=right {
                cells.push((row, col, String::new()));
            }
        }
        self.edit_cells(sheet, &cells)
    }

    /// Paste tab- and newline-separated text with its top left at `(top, left)`.
    pub fn paste_tsv(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        text: &str,
    ) -> Result<(), SheetError> {
        let mut cells = Vec::new();
        for (offset_row, line) in text.split('\n').enumerate() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() && offset_row > 0 {
                continue;
            }
            for (offset_col, value) in line.split('\t').enumerate() {
                cells.push((
                    top + offset_row as u32,
                    left + offset_col as u32,
                    value.to_owned(),
                ));
            }
        }
        self.edit_cells(sheet, &cells)
    }

    fn range(top: u32, left: u32, bottom: u32, right: u32) -> CellRange {
        CellRange::new(
            EngineCellRef::new(top, left),
            EngineCellRef::new(bottom, right),
        )
    }

    fn apply(&mut self, ops: Vec<Op>) -> Result<(), SheetError> {
        self.engine
            .apply_ops(ops, CalculationOptions::default())
            .map_err(|error| SheetError(error.to_string()))?;
        self.dirty = true;
        self.reload()
    }

    /// Merge a rectangle of cells.
    pub fn merge_cells(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
    ) -> Result<(), SheetError> {
        let sheet_id = SheetId(sheet as u32);
        self.apply(vec![Op::MergeCells {
            sheet: sheet_id,
            range: Self::range(top, left, bottom, right),
        }])
    }

    /// Split the merged range around a cell, when there is one.
    pub fn unmerge_cells(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
    ) -> Result<(), SheetError> {
        let sheet_id = SheetId(sheet as u32);
        self.apply(vec![Op::UnmergeCells {
            sheet: sheet_id,
            range: Self::range(top, left, bottom, right),
        }])
    }

    /// Pin the rows above and columns left of the selection anchor.
    pub fn freeze_panes(&mut self, sheet: usize, rows: u32, cols: u32) -> Result<(), SheetError> {
        self.apply(vec![Op::SetFreezePane {
            sheet: SheetId(sheet as u32),
            pane: Some(betteroffice_xlsx::FreezePane::new(
                rows,
                cols,
                EngineCellRef::new(rows, cols),
            )),
        }])
    }

    /// Remove the sheet's freeze pane.
    pub fn unfreeze_panes(&mut self, sheet: usize) -> Result<(), SheetError> {
        self.apply(vec![Op::SetFreezePane {
            sheet: SheetId(sheet as u32),
            pane: None,
        }])
    }

    /// Insert `count` rows before `at`.
    pub fn insert_rows(&mut self, sheet: usize, at: u32, count: u32) -> Result<(), SheetError> {
        self.apply(vec![Op::InsertRows {
            sheet: SheetId(sheet as u32),
            at,
            count: count.max(1),
        }])
    }

    /// Delete `count` rows starting at `at`.
    pub fn delete_rows(&mut self, sheet: usize, at: u32, count: u32) -> Result<(), SheetError> {
        self.apply(vec![Op::DeleteRows {
            sheet: SheetId(sheet as u32),
            at,
            count: count.max(1),
        }])
    }

    /// Insert `count` columns before `at`.
    pub fn insert_columns(&mut self, sheet: usize, at: u32, count: u32) -> Result<(), SheetError> {
        self.apply(vec![Op::InsertCols {
            sheet: SheetId(sheet as u32),
            at,
            count: count.max(1),
        }])
    }

    /// Delete `count` columns starting at `at`.
    pub fn delete_columns(&mut self, sheet: usize, at: u32, count: u32) -> Result<(), SheetError> {
        self.apply(vec![Op::DeleteCols {
            sheet: SheetId(sheet as u32),
            at,
            count: count.max(1),
        }])
    }

    pub fn can_undo(&self) -> bool {
        self.engine.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.engine.can_redo()
    }

    pub fn undo(&mut self) -> Result<(), SheetError> {
        self.engine
            .undo(CalculationOptions::default())
            .map_err(|error| SheetError(error.to_string()))?;
        self.dirty = true;
        self.reload()
    }

    pub fn redo(&mut self) -> Result<(), SheetError> {
        self.engine
            .redo(CalculationOptions::default())
            .map_err(|error| SheetError(error.to_string()))?;
        self.dirty = true;
        self.reload()
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// The workbook as the engine saves it, for the host to write out.
    pub fn save_bytes(&self) -> Result<Vec<u8>, SheetError> {
        self.engine
            .save()
            .map_err(|error| SheetError(error.to_string()))
    }
}

fn cell_value(cell: &betteroffice_xlsx::XlsxExportCell) -> CellValue {
    if let Some(formula) = &cell.formula {
        let cached = match &cell.value {
            XlsxExportValue::Number { value } => Some(*value),
            _ => None,
        };
        return CellValue::Formula {
            formula: formula.clone(),
            cached,
        };
    }
    match &cell.value {
        XlsxExportValue::Empty => CellValue::Empty,
        XlsxExportValue::Number { value } => CellValue::Number(*value),
        XlsxExportValue::Text { value } => CellValue::Text(value.clone()),
        XlsxExportValue::Bool { value } => CellValue::Bool(*value),
        XlsxExportValue::Error { .. } | XlsxExportValue::Unavailable { .. } => {
            CellValue::Text(cell.display_text.clone())
        }
    }
}

/// An A1 cell or range, such as "B2" or "A1:F20", as inclusive row/column bounds.
fn parse_range(a1: &str) -> Option<(u32, u32, u32, u32)> {
    let mut corners = a1.split(':');
    let first = parse_cell_ref(corners.next()?)?;
    let last = match corners.next() {
        Some(corner) => parse_cell_ref(corner)?,
        None => first,
    };
    Some((
        first.0.min(last.0),
        first.1.min(last.1),
        first.0.max(last.0),
        first.1.max(last.1),
    ))
}

fn parse_cell_ref(reference: &str) -> Option<(u32, u32)> {
    let reference = reference.trim_start_matches('$');
    let split = reference.find(|c: char| !c.is_ascii_alphabetic())?;
    let (letters, digits) = reference.split_at(split);
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    let mut column = 0u32;
    for ch in letters.chars() {
        column = column * 26 + (ch.to_ascii_uppercase() as u32 - 'A' as u32 + 1);
    }
    let row = digits
        .trim_start_matches('$')
        .parse::<u32>()
        .ok()
        .filter(|row| *row >= 1)?;
    Some((row - 1, column - 1))
}

/// The cell being edited, with the text the editor holds.
struct Editing {
    row: u32,
    col: u32,
    buffer: String,
    focus: bool,
}

pub struct SheetView {
    workbook: Workbook,
    meta: DocumentMeta,
    active_sheet: usize,
    selected: (u32, u32),
    /// Where a selection drag started.
    anchor: (u32, u32),
    editing: Option<Editing>,
    error: Option<String>,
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
                    edit: true,
                    save: true,
                    save_copy: true,
                    search: false,
                    selection: true,
                    export: true,
                    toc: false,
                },
                save_policy: SavePolicy::Editable,
                load_state: danmo_document_core::LoadState::Ready,
                source_path: None,
                dirty: false,
            },
            workbook,
            active_sheet: 0,
            selected: (0, 0),
            anchor: (0, 0),
            editing: None,
            error: None,
            scroll_to: None,
        }
    }

    /// Read-only workbook chrome: sheet tabs, selection and copy remain,
    /// while formatting, formula editing and cell mutation are disabled.
    pub fn read_only(mut self) -> Self {
        self.meta.save_policy = SavePolicy::ReadOnly;
        self.meta.capabilities.edit = false;
        self.meta.capabilities.save = false;
        self.meta.capabilities.save_copy = false;
        self.editing = None;
        self
    }

    fn editable(&self) -> bool {
        self.meta.capabilities.edit && self.meta.save_policy.allows_write_back()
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

    /// The selected rectangle: top row, left column, bottom row, right column.
    pub fn selection(&self) -> (u32, u32, u32, u32) {
        (
            self.anchor.0.min(self.selected.0),
            self.anchor.1.min(self.selected.1),
            self.anchor.0.max(self.selected.0),
            self.anchor.1.max(self.selected.1),
        )
    }

    fn in_selection(&self, row: u32, col: u32) -> bool {
        let (top, left, bottom, right) = self.selection();
        row >= top && row <= bottom && col >= left && col <= right
    }

    /// The selection as tab- and newline-separated text, as the engine formats it.
    pub fn selected_text(&self) -> String {
        let Some(sheet) = self.workbook.sheet(self.active_sheet) else {
            return String::new();
        };
        let (top, left, bottom, right) = self.selection();
        let mut rows = Vec::new();
        for row in top..=bottom {
            let cells: Vec<String> = (left..=right)
                .map(|col| sheet.cell_text(row, col))
                .collect();
            rows.push(cells.join("\t"));
        }
        rows.join("\n")
    }

    pub fn selected_value(&self) -> CellValue {
        self.workbook
            .sheet(self.active_sheet)
            .map(|sheet| sheet.cell(self.selected.0, self.selected.1).clone())
            .unwrap_or(CellValue::Empty)
    }

    pub fn is_dirty(&self) -> bool {
        self.workbook.is_dirty()
    }

    /// Commit the open editor, if any.
    pub fn commit(&mut self) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        let sheet = self.active_sheet;
        if let Err(error) =
            self.workbook
                .edit_cell(sheet, editing.row, editing.col, &editing.buffer)
        {
            self.error = Some(error.to_string());
        }
    }

    pub fn cancel(&mut self) {
        self.editing = None;
    }

    pub fn undo(&mut self) {
        self.commit();
        if let Err(error) = self.workbook.undo() {
            self.error = Some(error.to_string());
        }
    }

    pub fn redo(&mut self) {
        self.commit();
        if let Err(error) = self.workbook.redo() {
            self.error = Some(error.to_string());
        }
    }

    /// The edited workbook as the engine saves it.
    pub fn save_bytes(&self) -> Result<Vec<u8>, SheetError> {
        self.workbook.save_bytes()
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.handle_shortcuts(ui);
        let theme = theme(ui.ctx());
        self.meta.dirty = self.workbook.is_dirty();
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
                        self.commit();
                        self.active_sheet =
                            active.min(self.workbook.sheet_count().saturating_sub(1));
                        self.selected = (0, 0);
                        self.anchor = (0, 0);
                        self.error = None;
                    }
                });
            });

        if self.editable() {
            self.show_ribbon(ui);
            self.show_formula_bar(ui);
        }

        if let Some(error) = self.error.clone() {
            egui::Frame::new()
                .fill(theme.palette.bg_page)
                .inner_margin(egui::Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(error).size(11.5).color(theme.palette.danger));
                        if ui.small_button("关闭").clicked() {
                            self.error = None;
                        }
                    });
                });
        }

        self.show_grid(ui);
    }

    /// Common shortcuts: undo, redo, clear, copy and paste the selected cell.
    fn handle_shortcuts(&mut self, ui: &mut egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (undo, redo, clear, copy) = ui.input(|input| {
            let command = input.modifiers.command;
            let shift = input.modifiers.shift;
            (
                command && !shift && input.key_pressed(egui::Key::Z),
                command && shift && input.key_pressed(egui::Key::Z),
                input.key_pressed(egui::Key::Delete) || input.key_pressed(egui::Key::Backspace),
                command && input.key_pressed(egui::Key::C),
            )
        });
        let pasted = ui.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Paste(text) => Some(text.clone()),
                _ => None,
            })
        });
        if undo && self.editable() {
            self.undo();
        }
        if redo && self.editable() {
            self.redo();
        }
        let sheet = self.active_sheet;
        if clear && self.editable() {
            let (top, left, bottom, right) = self.selection();
            if let Err(error) = self.workbook.clear_cells(sheet, top, left, bottom, right) {
                self.error = Some(error.to_string());
            }
        }
        if copy {
            let text = self.selected_text();
            if !text.is_empty() {
                ui.ctx().copy_text(text);
            }
        }
        if let Some(text) = pasted.filter(|_| self.editable()) {
            let (top, left) = (self.selection().0, self.selection().1);
            if let Err(error) = self.workbook.paste_tsv(sheet, top, left, &text) {
                self.error = Some(error.to_string());
            }
        }
    }

    /// The formatting ribbon, in the native viewer's groups.
    fn show_ribbon(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let mut number_format = None;
        let (top, left, bottom, right) = self.selection();
        let formatting = self
            .workbook
            .formatting(self.active_sheet, top, left, bottom, right)
            .unwrap_or_default();
        let current_bold = formatting.bold.unwrap_or(false);
        let current_italic = formatting.italic.unwrap_or(false);
        let current_align = formatting.horizontal_alignment;
        let mut bold = None;
        let mut italic = None;
        let mut fill = None;
        let mut align = None;
        let mut merge: Option<bool> = None;
        let mut row_op: Option<RowOp> = None;
        let mut border: Option<BorderPreset> = None;
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ribbon_group(ui, "历史", |ui| {
                        if ribbon_action(ui, Icon::Undo, "撤销", self.workbook.can_undo()) {
                            self.undo();
                        }
                        if ribbon_action(ui, Icon::Redo, "恢复", self.workbook.can_redo()) {
                            self.redo();
                        }
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "数字", |ui| {
                        MenuButton::new("数字格式")
                            .icon(Icon::Grid)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, format) in [
                                    ("自动", NumberFormatMutation::Automatic),
                                    ("数字", NumberFormatMutation::Number),
                                    ("百分比", NumberFormatMutation::Percent),
                                    ("货币", NumberFormatMutation::Currency),
                                    ("日期", NumberFormatMutation::Date),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        number_format = Some(format.clone());
                                    }
                                }
                            });
                        ui.label(
                            RichText::new(number_format_label(formatting.number_format))
                                .size(10.0)
                                .color(theme.palette.label_tertiary),
                        );
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "字体", |ui| {
                        if ribbon_toggle(ui, Icon::Bold, "加粗", current_bold) {
                            bold = Some(!current_bold);
                        }
                        if ribbon_toggle(ui, Icon::Italic, "倾斜", current_italic) {
                            italic = Some(!current_italic);
                        }
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "颜色", |ui| {
                        MenuButton::new("填充颜色")
                            .icon(Icon::Palette)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, color) in [
                                    ("浅强调", fill_hex(theme.palette.accent_tint)),
                                    ("强调色", fill_hex(theme.palette.accent)),
                                    ("浅灰", fill_hex(theme.palette.fill_secondary)),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        fill = Some(color);
                                    }
                                }
                            });
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "边框", |ui| {
                        MenuButton::new("边框")
                            .icon(Icon::Square)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, preset) in [
                                    ("所有边框", BorderPreset::All),
                                    ("外边框", BorderPreset::Outer),
                                    ("内部边框", BorderPreset::Inner),
                                    ("无边框", BorderPreset::None),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        border = Some(preset);
                                    }
                                }
                            });
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "对齐", |ui| {
                        for (icon, label, value) in [
                            (Icon::AlignLeft, "左对齐", HorizontalAlignment::Left),
                            (Icon::AlignCenter, "居中", HorizontalAlignment::Center),
                            (Icon::AlignRight, "右对齐", HorizontalAlignment::Right),
                        ] {
                            let selected = current_align == Some(value);
                            if ribbon_toggle(ui, icon, label, selected) {
                                align = Some(value);
                            }
                        }
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "合并", |ui| {
                        let (top, left, bottom, right) = self.selection();
                        let merged = self
                            .workbook
                            .sheet(self.active_sheet)
                            .and_then(|sheet| sheet.merge_at(top, left))
                            .is_some();
                        let multi = top != bottom || left != right;
                        MenuButton::new("合并单元格")
                            .icon(Icon::Grid)
                            .icon_only(true)
                            .show(ui, |ui| {
                                if menu_item(ui, "合并单元格", None, None, !multi).clicked() {
                                    merge = Some(false);
                                }
                                if menu_item(ui, "取消合并", None, None, !merged).clicked() {
                                    merge = Some(true);
                                }
                            });
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "行列", |ui| {
                        MenuButton::new("插入或删除行列")
                            .icon(Icon::List)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, op) in [
                                    ("在上方插入行", RowOp::InsertRows),
                                    ("删除所选行", RowOp::DeleteRows),
                                    ("在左侧插入列", RowOp::InsertColumns),
                                    ("删除所选列", RowOp::DeleteColumns),
                                    ("冻结到当前单元格", RowOp::Freeze),
                                    ("取消冻结", RowOp::Unfreeze),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        row_op = Some(op);
                                    }
                                }
                            });
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "编辑", |ui| {
                        if ribbon_action(ui, Icon::Copy, "复制单元格", true) {
                            let text = self.selected_text();
                            if !text.is_empty() {
                                ui.ctx().copy_text(text);
                            }
                        }
                    });
                });
            });

        let (row, col) = self.selected;
        let sheet = self.active_sheet;
        if let Some(format) = number_format {
            if let Err(error) = self.workbook.set_number_format(sheet, row, col, format) {
                self.error = Some(error.to_string());
            }
        }
        if let Some(value) = bold {
            let patch = StylePatch {
                bold: Some(value),
                ..Default::default()
            };
            if let Err(error) = self.workbook.patch_style(sheet, row, col, patch) {
                self.error = Some(error.to_string());
            }
        }
        if let Some(value) = italic {
            let patch = StylePatch {
                italic: Some(value),
                ..Default::default()
            };
            if let Err(error) = self.workbook.patch_style(sheet, row, col, patch) {
                self.error = Some(error.to_string());
            }
        }
        if let Some(color) = fill {
            let patch = StylePatch {
                fill_color: Some(color),
                ..Default::default()
            };
            if let Err(error) = self.workbook.patch_style(sheet, row, col, patch) {
                self.error = Some(error.to_string());
            }
        }
        if let Some(value) = align {
            let patch = StylePatch {
                horizontal_alignment: Some(value),
                ..Default::default()
            };
            if let Err(error) = self.workbook.patch_style(sheet, row, col, patch) {
                self.error = Some(error.to_string());
            }
        }
        let (top, left, bottom, right) = self.selection();
        if let Some(unmerge) = merge {
            let result = if unmerge {
                self.workbook.unmerge_cells(sheet, top, left, bottom, right)
            } else {
                self.workbook.merge_cells(sheet, top, left, bottom, right)
            };
            if let Err(error) = result {
                self.error = Some(error.to_string());
            }
        }
        if let Some(preset) = border {
            let patch = StylePatch {
                border: Some(BorderPatch {
                    preset: Some(preset),
                    style: Some(BorderLineStyle::Solid),
                    color: Some("#3a3a40".to_owned()),
                }),
                ..Default::default()
            };
            if let Err(error) = self
                .workbook
                .patch_style_range(sheet, top, left, bottom, right, patch)
            {
                self.error = Some(error.to_string());
            }
        }
        if let Some(op) = row_op {
            let rows = bottom - top + 1;
            let cols = right - left + 1;
            let result = match op {
                RowOp::InsertRows => self.workbook.insert_rows(sheet, top, rows),
                RowOp::DeleteRows => self.workbook.delete_rows(sheet, top, rows),
                RowOp::InsertColumns => self.workbook.insert_columns(sheet, left, cols),
                RowOp::DeleteColumns => self.workbook.delete_columns(sheet, left, cols),
                RowOp::Freeze => self.workbook.freeze_panes(sheet, top, left),
                RowOp::Unfreeze => self.workbook.unfreeze_panes(sheet),
            };
            if let Err(error) = result {
                self.error = Some(error.to_string());
            }
        }
    }

    fn show_formula_bar(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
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
                    let mut input = match &self.editing {
                        Some(editing) => editing.buffer.clone(),
                        None => self.workbook.cell_input(
                            self.active_sheet,
                            self.selected.0,
                            self.selected.1,
                        ),
                    };
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut input)
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Monospace)
                            .hint_text("输入值或以 = 开头的公式，回车提交"),
                    );
                    if response.changed() {
                        if let Some(editing) = &mut self.editing {
                            editing.buffer = input.clone();
                        } else {
                            self.editing = self.editable().then_some(Editing {
                                row: self.selected.0,
                                col: self.selected.1,
                                buffer: input.clone(),
                                focus: false,
                            });
                        }
                    }
                    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
                    if (enter && response.has_focus()) || response.lost_focus() {
                        self.commit();
                    }
                });
            });
    }

    /// One cell painted in the frozen overlay.
    #[allow(clippy::too_many_arguments)]
    fn paint_overlay_cell(
        &self,
        painter: &egui::Painter,
        theme: &Theme,
        sheet: &Sheet,
        row: u32,
        col: u32,
        at: egui::Pos2,
        width: f32,
        height: f32,
    ) {
        let rect = egui::Rect::from_min_size(at, Vec2::new(width, height));
        if self.in_selection(row, col) {
            painter.rect_filled(rect, CornerRadius::ZERO, theme.palette.accent_tint);
        } else if row % 2 == 1 {
            painter.rect_filled(rect, CornerRadius::ZERO, theme.palette.surface_inset);
        }
        painter.line_segment(
            [rect.left_top(), rect.left_bottom()],
            Stroke::new(1.0, theme.palette.border_hairline),
        );
        painter.line_segment(
            [rect.left_top(), rect.right_top()],
            Stroke::new(1.0, theme.palette.border_hairline),
        );
        let text = sheet.cell_text(row, col);
        if text.is_empty() {
            return;
        }
        let galley = painter.layout_no_wrap(
            truncate(&text, 60),
            theme.font_id(TextRole::Caption),
            theme.palette.label_secondary,
        );
        painter
            .with_clip_rect(rect.shrink2(Vec2::new(3.0, 2.0)))
            .galley(
                egui::Pos2::new(rect.left() + 4.0, rect.center().y - galley.size().y / 2.0),
                galley,
                theme.palette.label_secondary,
            );
    }

    fn show_grid(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let Some(sheet) = self.workbook.sheet(self.active_sheet) else {
            return;
        };
        let sheet_index = self.active_sheet;
        let rows = sheet.max_row.max(MIN_GRID_ROWS);
        let cols = sheet.max_col.max(MIN_GRID_COLS);
        let content = self
            .workbook
            .cell_rect(sheet_index, rows - 1, cols - 1)
            .map(|rect| (rect.0 + rect.2, rect.1 + rect.3))
            .unwrap_or((cols as f32 * DEFAULT_COL_WIDTH, rows as f32 * 20.0));
        let (content_w, content_h) = content;

        let mut clicked = None;
        let mut header_frame = None;
        self.scroll_to = None;
        egui::ScrollArea::both()
            .id_salt("sheet-grid")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(
                        content_w.max(ui.available_width()) + ROW_HEADER,
                        content_h.max(ui.available_height()) + COL_HEADER,
                    ),
                    Sense::click_and_drag(),
                );
                let painter = ui.painter().with_clip_rect(ui.clip_rect());
                let body = rect.min + Vec2::new(ROW_HEADER, COL_HEADER);
                let body_viewport = egui::Rect::from_min_max(
                    viewport.min - Vec2::new(ROW_HEADER, COL_HEADER),
                    viewport.max,
                );
                painter.rect_filled(rect, CornerRadius::ZERO, theme.palette.bg_page);

                let first_col = self
                    .workbook
                    .column_at(sheet_index, body_viewport.min.x.max(0.0));
                let last_col = self
                    .workbook
                    .column_at(sheet_index, body_viewport.max.x.max(0.0))
                    .min(cols - 1);
                let first_row = self
                    .workbook
                    .row_at(sheet_index, body_viewport.min.y.max(0.0));
                let last_row = self
                    .workbook
                    .row_at(sheet_index, body_viewport.max.y.max(0.0))
                    .min(rows - 1);
                header_frame = Some((
                    ui.clip_rect(),
                    rect,
                    first_row,
                    last_row,
                    first_col,
                    last_col,
                ));

                let sheet = match self.workbook.sheet(sheet_index) {
                    Some(sheet) => sheet,
                    None => return,
                };
                for row in first_row..=last_row {
                    for col in first_col..=last_col {
                        let Some((x, y, w, h)) = self.workbook.cell_rect(sheet_index, row, col)
                        else {
                            continue;
                        };
                        if w < 1.0 || h < 1.0 {
                            continue;
                        }
                        let cell_rect = egui::Rect::from_min_size(
                            egui::Pos2::new(body.x + x, body.y + y),
                            Vec2::new(w, h),
                        );
                        // A merged span draws once, at its anchor.
                        let span = sheet.merge_at(row, col);
                        if let Some((top, left, _, _)) = span {
                            if (row, col) != (top, left) {
                                continue;
                            }
                        }
                        let selected = self.in_selection(row, col);
                        let (fill, stroke) = if selected {
                            (theme.palette.accent_tint, theme.palette.border_hairline)
                        } else if row % 2 == 1 {
                            (theme.palette.surface_inset, theme.palette.border_hairline)
                        } else {
                            (Color32::TRANSPARENT, theme.palette.border_hairline)
                        };
                        let draw_rect = match span {
                            Some((_, _, bottom, right)) => {
                                match self.workbook.cell_rect(sheet_index, bottom, right) {
                                    Some((_, _, rw, rh)) => egui::Rect::from_min_size(
                                        cell_rect.min,
                                        Vec2::new(x + rw - x, y + rh - y),
                                    ),
                                    None => cell_rect,
                                }
                            }
                            None => cell_rect,
                        };
                        if fill != Color32::TRANSPARENT {
                            painter.rect_filled(draw_rect, CornerRadius::ZERO, fill);
                        }
                        painter.line_segment(
                            [draw_rect.left_top(), draw_rect.left_bottom()],
                            Stroke::new(1.0, stroke),
                        );
                        painter.line_segment(
                            [draw_rect.left_top(), draw_rect.right_top()],
                            Stroke::new(1.0, stroke),
                        );
                        let text = sheet.cell_text(row, col);
                        if !text.is_empty()
                            && self.editing.as_ref().map(|e| (e.row, e.col)) != Some((row, col))
                        {
                            let galley = painter.layout_no_wrap(
                                truncate(&text, 60),
                                theme.font_id(TextRole::Caption),
                                theme.palette.label_secondary,
                            );
                            let clip =
                                painter.with_clip_rect(draw_rect.shrink2(Vec2::new(3.0, 2.0)));
                            clip.galley(
                                egui::Pos2::new(
                                    draw_rect.left() + 4.0,
                                    draw_rect.center().y - galley.size().y / 2.0,
                                ),
                                galley,
                                theme.palette.label_secondary,
                            );
                        }
                    }
                }

                // The selection rectangle, drawn once around its bounds.
                let (top, left, bottom, right) = self.selection();
                if let (Some((x1, y1, _, _)), Some((x2, y2, w2, h2))) = (
                    self.workbook.cell_rect(sheet_index, top, left),
                    self.workbook.cell_rect(sheet_index, bottom, right),
                ) {
                    painter.rect_stroke(
                        egui::Rect::from_min_max(
                            egui::Pos2::new(body.x + x1, body.y + y1),
                            egui::Pos2::new(body.x + x2 + w2, body.y + y2 + h2),
                        ),
                        CornerRadius::ZERO,
                        Stroke::new(1.5, theme.palette.accent),
                        egui::StrokeKind::Inside,
                    );
                }

                // Pointers select a cell or a range; a second click on one cell edits.
                let pointer_cell = |pos: egui::Pos2| {
                    (
                        self.workbook
                            .row_at(sheet_index, pos.y - body.y)
                            .min(rows - 1),
                        self.workbook
                            .column_at(sheet_index, pos.x - body.x)
                            .min(cols - 1),
                    )
                };
                if response.drag_started() || response.clicked() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if pos.x > rect.left() + ROW_HEADER && pos.y > rect.top() + COL_HEADER {
                            let (row, col) = pointer_cell(pos);
                            let single = self.selection() == (row, col, row, col);
                            if response.clicked() && single && self.selected == (row, col) {
                                self.begin_edit(row, col);
                            } else {
                                self.commit();
                                self.anchor = (row, col);
                                self.selected = (row, col);
                            }
                            clicked = Some((row, col));
                        }
                    }
                } else if response.dragged() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if pos.x > rect.left() + ROW_HEADER && pos.y > rect.top() + COL_HEADER {
                            let (row, col) = pointer_cell(pos);
                            self.selected = (row, col);
                            clicked = Some((row, col));
                        }
                    }
                }

                // The open editor floats over its cell.
                if let Some(editing) = self.editing.as_mut() {
                    let (row, col) = (editing.row, editing.col);
                    if let Some((x, y, w, h)) = self.workbook.cell_rect(sheet_index, row, col) {
                        let edit_rect = egui::Rect::from_min_size(
                            egui::Pos2::new(body.x + x, body.y + y),
                            Vec2::new(w.max(120.0), h.max(20.0)),
                        );
                        let mut buffer = editing.buffer.clone();
                        let response = ui.put(
                            edit_rect,
                            egui::TextEdit::singleline(&mut buffer)
                                .font(egui::TextStyle::Monospace)
                                .margin(egui::Margin::symmetric(4, 2)),
                        );
                        if response.changed() {
                            editing.buffer = buffer;
                        }
                        if editing.focus {
                            response.request_focus();
                            editing.focus = false;
                        }
                        let (enter, escape, tab) = ui.input(|input| {
                            (
                                input.key_pressed(egui::Key::Enter),
                                input.key_pressed(egui::Key::Escape),
                                input.key_pressed(egui::Key::Tab),
                            )
                        });
                        if enter || tab {
                            let advance = if tab { 1 } else { 0 };
                            self.commit();
                            self.selected = ((row).min(rows - 1), (col + advance).min(cols - 1));
                            clicked = Some(self.selected);
                        } else if escape {
                            self.cancel();
                        } else if response.lost_focus() {
                            self.commit();
                        }
                    }
                }
            });

        // Sticky headers: the bands stay at the scroll area's edges.
        if let Some((clip, rect, first_row, last_row, first_col, last_col)) = header_frame {
            let top = clip.top();
            let left = clip.left();
            let body = rect.min + Vec2::new(ROW_HEADER, COL_HEADER);
            let painter = ui.painter().with_clip_rect(clip);
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::Pos2::new(left, top),
                    Vec2::new(clip.width(), COL_HEADER),
                ),
                CornerRadius::ZERO,
                theme.palette.bg_base,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::Pos2::new(left, top + COL_HEADER),
                    Vec2::new(ROW_HEADER, (clip.height() - COL_HEADER).max(0.0)),
                ),
                CornerRadius::ZERO,
                theme.palette.bg_base,
            );
            let columns = painter.with_clip_rect(egui::Rect::from_min_max(
                egui::Pos2::new(left + ROW_HEADER, top),
                clip.max,
            ));
            for col in first_col..=last_col {
                let Some((x, _, w, _)) = self.workbook.cell_rect(sheet_index, 0, col) else {
                    continue;
                };
                if w < 1.0 {
                    continue;
                }
                let header = egui::Rect::from_min_size(
                    egui::Pos2::new(body.x + x, top),
                    Vec2::new(w, COL_HEADER),
                );
                columns.rect_filled(header, CornerRadius::ZERO, theme.palette.fill_secondary);
                let label = columns.layout_no_wrap(
                    column_label(col),
                    theme.font_id(TextRole::Caption),
                    theme.palette.label_tertiary,
                );
                columns.galley(
                    egui::Pos2::new(
                        header.center().x - label.size().x / 2.0,
                        header.center().y - label.size().y / 2.0,
                    ),
                    label,
                    theme.palette.label_tertiary,
                );
            }
            let rows_painter = painter.with_clip_rect(egui::Rect::from_min_max(
                egui::Pos2::new(left, top + COL_HEADER),
                clip.max,
            ));
            for row in first_row..=last_row {
                let Some((_, y, _, h)) = self.workbook.cell_rect(sheet_index, row, 0) else {
                    continue;
                };
                if h < 1.0 {
                    continue;
                }
                let header = egui::Rect::from_min_size(
                    egui::Pos2::new(left, body.y + y),
                    Vec2::new(ROW_HEADER, h),
                );
                rows_painter.rect_filled(header, CornerRadius::ZERO, theme.palette.bg_base);
                let label = rows_painter.layout_no_wrap(
                    (row + 1).to_string(),
                    theme.font_id(TextRole::Caption),
                    theme.palette.label_tertiary,
                );
                rows_painter.galley(
                    egui::Pos2::new(
                        header.right() - 8.0 - label.size().x,
                        header.center().y - label.size().y / 2.0,
                    ),
                    label,
                    theme.palette.label_tertiary,
                );
            }
            painter.line_segment(
                [
                    egui::Pos2::new(left + ROW_HEADER, top),
                    egui::Pos2::new(left + ROW_HEADER, clip.bottom()),
                ],
                Stroke::new(1.0, theme.palette.border_hairline),
            );
            painter.line_segment(
                [
                    egui::Pos2::new(left, top + COL_HEADER),
                    egui::Pos2::new(clip.right(), top + COL_HEADER),
                ],
                Stroke::new(1.0, theme.palette.border_hairline),
            );
        }

        // Frozen panes: the pinned rows and columns ride over the scrolling cells.
        if let Some((clip, rect, first_row, last_row, first_col, last_col)) = header_frame {
            if let Some(sheet) = self.workbook.sheet(sheet_index) {
                let (frozen_rows, frozen_cols) = (sheet.frozen_rows, sheet.frozen_cols);
                if frozen_rows > 0 || frozen_cols > 0 {
                    let body = rect.min + Vec2::new(ROW_HEADER, COL_HEADER);
                    let pinned = egui::Pos2::new(clip.left() + ROW_HEADER, clip.top() + COL_HEADER);
                    let frozen_w = self
                        .workbook
                        .cell_rect(sheet_index, 0, frozen_cols)
                        .map(|cell| cell.0)
                        .unwrap_or(0.0);
                    let frozen_h = self
                        .workbook
                        .cell_rect(sheet_index, frozen_rows, 0)
                        .map(|cell| cell.1)
                        .unwrap_or(0.0);
                    let overlay = ui
                        .painter()
                        .with_clip_rect(egui::Rect::from_min_max(pinned, clip.max));
                    for row in 0..frozen_rows {
                        let Some((_, y, _, h)) = self.workbook.cell_rect(sheet_index, row, 0)
                        else {
                            continue;
                        };
                        for col in first_col..=last_col {
                            let Some((x, _, w, _)) = self.workbook.cell_rect(sheet_index, 0, col)
                            else {
                                continue;
                            };
                            if w < 1.0 || h < 1.0 {
                                continue;
                            }
                            let screen_x = if col < frozen_cols {
                                pinned.x + x
                            } else {
                                body.x + x
                            };
                            self.paint_overlay_cell(
                                &overlay,
                                &theme,
                                sheet,
                                row,
                                col,
                                egui::Pos2::new(screen_x, pinned.y + y),
                                w,
                                h,
                            );
                        }
                    }
                    for col in 0..frozen_cols {
                        let Some((x, _, w, _)) = self.workbook.cell_rect(sheet_index, 0, col)
                        else {
                            continue;
                        };
                        for row in first_row..=last_row {
                            if row < frozen_rows {
                                continue;
                            }
                            let Some((_, y, _, h)) = self.workbook.cell_rect(sheet_index, row, 0)
                            else {
                                continue;
                            };
                            if w < 1.0 || h < 1.0 {
                                continue;
                            }
                            self.paint_overlay_cell(
                                &overlay,
                                &theme,
                                sheet,
                                row,
                                col,
                                egui::Pos2::new(pinned.x + x, body.y + y),
                                w,
                                h,
                            );
                        }
                    }
                    if frozen_cols > 0 {
                        overlay.line_segment(
                            [
                                egui::Pos2::new(pinned.x + frozen_w, pinned.y),
                                egui::Pos2::new(pinned.x + frozen_w, clip.bottom()),
                            ],
                            Stroke::new(1.5, theme.palette.accent),
                        );
                    }
                    if frozen_rows > 0 {
                        overlay.line_segment(
                            [
                                egui::Pos2::new(pinned.x, pinned.y + frozen_h),
                                egui::Pos2::new(clip.right(), pinned.y + frozen_h),
                            ],
                            Stroke::new(1.5, theme.palette.accent),
                        );
                    }
                }
            }
        }

        if let Some((row, col)) = clicked {
            self.selected = (row, col);
        }
        if self.scroll_to.take().is_some() || clicked.is_some() {
            ui.ctx().request_repaint();
        }
    }

    fn begin_edit(&mut self, row: u32, col: u32) {
        let input = self.workbook.cell_input(self.active_sheet, row, col);
        self.editing = self.editable().then_some(Editing {
            row,
            col,
            buffer: input,
            focus: true,
        });
        self.selected = (row, col);
    }
}

/// A short label for the selected cells' number format.
fn number_format_label(kind: Option<betteroffice_xlsx::NumberFormatKind>) -> &'static str {
    use betteroffice_xlsx::NumberFormatKind;
    match kind {
        Some(NumberFormatKind::Automatic) | None => "自动",
        Some(NumberFormatKind::PlainText) => "文本",
        Some(NumberFormatKind::Number) => "数字",
        Some(NumberFormatKind::Percent) => "百分比",
        Some(NumberFormatKind::Scientific) => "科学",
        Some(NumberFormatKind::Currency) => "货币",
        Some(NumberFormatKind::Date) => "日期",
        Some(NumberFormatKind::Time) => "时间",
        Some(NumberFormatKind::Custom) => "自定义",
    }
}

/// Row and column operations the ribbon offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowOp {
    InsertRows,
    DeleteRows,
    InsertColumns,
    DeleteColumns,
    Freeze,
    Unfreeze,
}

/// A palette colour as the `#rrggbb` an engine fill takes.
fn fill_hex(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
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
    fn geometry_comes_from_the_engine() {
        let workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        let (x, y, w, h) = workbook.cell_rect(0, 0, 0).expect("A1");
        assert!(x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0);
        assert_eq!(workbook.row_at(0, y + h / 2.0), 0);
        assert_eq!(workbook.column_at(0, x + w / 2.0), 0);
    }

    #[test]
    fn edits_go_through_the_engine() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook.edit_cell(0, 0, 0, "新标题").expect("edit");
        assert_eq!(
            workbook.sheet(0).expect("sheet").cell(0, 0).display(),
            "新标题"
        );
        workbook.edit_cell(0, 7, 0, "=1+2").expect("formula");
        assert_eq!(workbook.sheet(0).expect("sheet").cell_text(7, 0), "3");
        assert!(workbook.is_dirty());
        assert!(workbook.can_undo());
        workbook.undo().expect("undo");
        assert_eq!(workbook.sheet(0).expect("sheet").cell_text(7, 0), "");
        let saved = workbook.save_bytes().expect("save");
        assert!(!saved.is_empty());
    }

    #[test]
    fn merges_and_splits_a_range() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook.merge_cells(0, 0, 0, 0, 1).expect("merge");
        assert!(workbook.sheet(0).expect("sheet").merge_at(0, 0).is_some());
        workbook.unmerge_cells(0, 0, 0, 0, 1).expect("unmerge");
        assert!(workbook.sheet(0).expect("sheet").merge_at(0, 0).is_none());
    }

    #[test]
    fn inserts_and_deletes_rows() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        assert_eq!(workbook.sheet(0).expect("sheet").cell_text(1, 0), "上下文");
        workbook.insert_rows(0, 1, 1).expect("insert row");
        assert_eq!(workbook.sheet(0).expect("sheet").cell_text(2, 0), "上下文");
        workbook.delete_rows(0, 1, 1).expect("delete row");
        assert_eq!(workbook.sheet(0).expect("sheet").cell_text(1, 0), "上下文");
    }

    #[test]
    fn pastes_tsv_and_clears_a_range() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .paste_tsv(0, 7, 0, "甲\t乙\n丙\t丁")
            .expect("paste tsv");
        let sheet = workbook.sheet(0).expect("sheet");
        assert_eq!(sheet.cell_text(7, 0), "甲");
        assert_eq!(sheet.cell_text(7, 1), "乙");
        assert_eq!(sheet.cell_text(8, 0), "丙");
        workbook.clear_cells(0, 7, 0, 8, 1).expect("clear");
        assert_eq!(workbook.sheet(0).expect("sheet").cell_text(7, 0), "");
    }

    #[test]
    fn reports_selection_formatting() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .patch_style(
                0,
                0,
                0,
                StylePatch {
                    bold: Some(true),
                    ..Default::default()
                },
            )
            .expect("bold");
        let formatting = workbook.formatting(0, 0, 0, 0, 0).expect("formatting");
        assert_eq!(formatting.bold, Some(true));
    }

    #[test]
    fn applies_border_presets() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .patch_style_range(
                0,
                0,
                0,
                1,
                1,
                StylePatch {
                    border: Some(BorderPatch {
                        preset: Some(BorderPreset::All),
                        style: Some(BorderLineStyle::Solid),
                        color: Some("#000000".to_owned()),
                    }),
                    ..Default::default()
                },
            )
            .expect("border");
        let formatting = workbook.formatting(0, 0, 0, 1, 1).expect("formatting");
        assert_eq!(formatting.border_preset, Some(BorderPreset::All));
    }

    #[test]
    fn freezes_and_unfreezes_panes() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook.freeze_panes(0, 2, 1).expect("freeze");
        let sheet = workbook.sheet(0).expect("sheet");
        assert_eq!((sheet.frozen_rows, sheet.frozen_cols), (2, 1));
        workbook.unfreeze_panes(0).expect("unfreeze");
        let sheet = workbook.sheet(0).expect("sheet");
        assert_eq!((sheet.frozen_rows, sheet.frozen_cols), (0, 0));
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
    fn view_meta_is_editable() {
        let view = SheetView::from_bytes(SAMPLE.to_vec()).expect("view");
        assert_eq!(view.meta().save_policy, SavePolicy::Editable);
        assert!(view.meta().can_write_back());
        let read_only = SheetView::from_bytes(SAMPLE.to_vec())
            .expect("view")
            .read_only();
        assert_eq!(read_only.meta().save_policy, SavePolicy::ReadOnly);
        assert!(!read_only.meta().capabilities.edit);
    }
}
