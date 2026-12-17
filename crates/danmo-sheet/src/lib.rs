//! Read-only spreadsheet (xlsx) surface backed by BetterOffice's XLSX engine.
//!
//! BetterOffice opens the workbook, recalculates formulas and owns cell geometry
//! (column widths, row heights, merges); this crate draws a virtualized native
//! grid over that geometry and edits cells through the engine's own edit API.
//! Nothing is written to disk unless the host asks for `save_bytes`.

use std::collections::BTreeMap;

use egui::text::LayoutJob;
use egui::{Color32, CornerRadius, RichText, Sense, Stroke, TextFormat, Vec2};

use betteroffice_xlsx::{
    BorderLineStyle, BorderPatch, BorderPreset, CalculationOptions, CellRange,
    CellRef as EngineCellRef, DifferentialFormat, HorizontalAlignment, Hyperlink,
    NumberFormatMutation, Op, SheetId, StylePatch, StyleProperty, TextWrapping, VerticalAlignment,
    XlsxAnchor, XlsxExportOptions, XlsxExportValue,
};

use danmo_document_core::{
    DocumentCapabilities, DocumentKind, DocumentMeta, DocumentView, EngineSnapshot, SavePolicy,
};
use danmo_ui_core::{Icon, TextRole, Theme};
use danmo_ui_egui::{
    menu_item, ribbon_action, ribbon_divider, ribbon_group, ribbon_toggle, theme, Button,
    ControlSize, IconButton, MenuButton, TabItem, Tabs, TextInput,
};

type ReplacementBatch = (usize, Vec<(u32, u32, String)>);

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

/// Direction for filling a selected range from its first row or column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillDirection {
    Down,
    Right,
}

/// Sort direction for a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortOrder {
    Ascending,
    Descending,
}

fn sort_rank(value: &CellValue) -> u8 {
    match value {
        CellValue::Number(_) => 0,
        CellValue::Formula {
            cached: Some(_), ..
        } => 0,
        CellValue::Text(_) => 1,
        CellValue::Formula { cached: None, .. } => 1,
        CellValue::Bool(_) => 2,
        CellValue::Empty => 3,
    }
}

fn sort_number(value: &CellValue) -> Option<f64> {
    match value {
        CellValue::Number(number) => Some(*number),
        CellValue::Formula {
            cached: Some(number),
            ..
        } => Some(*number),
        _ => None,
    }
}

fn sort_text(value: &CellValue) -> Option<&str> {
    match value {
        CellValue::Text(text) => Some(text),
        CellValue::Formula {
            formula,
            cached: None,
        } => Some(formula),
        _ => None,
    }
}

fn compare_sort_values(
    left: &CellValue,
    right: &CellValue,
    order: SortOrder,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let left_rank = sort_rank(left);
    let right_rank = sort_rank(right);
    if left_rank == 3 || right_rank == 3 {
        return left_rank.cmp(&right_rank);
    }
    let ascending = match left_rank.cmp(&right_rank) {
        Ordering::Equal => match left_rank {
            0 => sort_number(left)
                .unwrap_or(0.0)
                .total_cmp(&sort_number(right).unwrap_or(0.0)),
            1 => {
                let a = sort_text(left).unwrap_or_default();
                let b = sort_text(right).unwrap_or_default();
                a.to_lowercase()
                    .cmp(&b.to_lowercase())
                    .then_with(|| a.cmp(b))
            }
            _ => match (left, right) {
                (CellValue::Bool(a), CellValue::Bool(b)) => a.cmp(b),
                _ => Ordering::Equal,
            },
        },
        other => other,
    };
    match order {
        SortOrder::Ascending => ascending,
        SortOrder::Descending => ascending.reverse(),
    }
}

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

/// Resolved visual formatting for one cell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CellVisualStyle {
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    pub font_size: Option<f32>,
    pub text_color: Option<Color32>,
    pub fill: Option<Color32>,
    pub align: Option<HorizontalAlignment>,
    pub valign: Option<VerticalAlignment>,
    pub wrap: bool,
}

/// Operators accepted by a cell-value conditional format rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConditionalOperator {
    GreaterThan,
    LessThan,
    GreaterThanOrEqual,
    LessThanOrEqual,
    Equal,
    NotEqual,
    Between,
}

impl ConditionalOperator {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GreaterThan => "greaterThan",
            Self::LessThan => "lessThan",
            Self::GreaterThanOrEqual => "greaterThanOrEqual",
            Self::LessThanOrEqual => "lessThanOrEqual",
            Self::Equal => "equal",
            Self::NotEqual => "notEqual",
            Self::Between => "between",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::GreaterThan => "大于",
            Self::LessThan => "小于",
            Self::GreaterThanOrEqual => "大于等于",
            Self::LessThanOrEqual => "小于等于",
            Self::Equal => "等于",
            Self::NotEqual => "不等于",
            Self::Between => "介于",
        }
    }

    pub fn needs_two_values(self) -> bool {
        matches!(self, Self::Between)
    }
}

/// A conditional format rule loaded from the workbook model.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetConditionalFormat {
    pub id: String,
    pub top: u32,
    pub left: u32,
    pub bottom: u32,
    pub right: u32,
    pub operator: String,
    pub formulas: Vec<String>,
    pub priority: u32,
    pub fill: Option<Color32>,
    pub text_color: Option<Color32>,
    pub bold: bool,
}

impl SheetConditionalFormat {
    pub fn contains(&self, row: u32, col: u32) -> bool {
        row >= self.top && row <= self.bottom && col >= self.left && col <= self.right
    }
}

/// A workbook or sheet-scoped defined name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinedNameInfo {
    pub name: String,
    pub refers_to: String,
    /// Zero-based sheet index when the name is local to one sheet.
    pub sheet: Option<usize>,
    pub hidden: bool,
}

/// A hyperlink attached to a cell or range on a sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetHyperlink {
    pub top: u32,
    pub left: u32,
    pub bottom: u32,
    pub right: u32,
    pub target: String,
    pub tooltip: Option<String>,
}

impl SheetHyperlink {
    pub fn contains(&self, row: u32, col: u32) -> bool {
        row >= self.top && row <= self.bottom && col >= self.left && col <= self.right
    }
}

/// A sheet's cells and the geometry the engine gave them.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub name: String,
    pub index: u32,
    rows: BTreeMap<u32, BTreeMap<u32, CellValue>>,
    styles: BTreeMap<(u32, u32), CellVisualStyle>,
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
    /// Auto-filter range as (top row, left column, bottom row, right column).
    pub auto_filter: Option<(u32, u32, u32, u32)>,
    /// Defined names loaded from the workbook model.
    pub defined_names: Vec<DefinedNameInfo>,
    /// Hyperlinks attached to cells on this sheet.
    pub hyperlinks: Vec<SheetHyperlink>,
    /// Conditional formatting rules loaded from the workbook model.
    pub conditional_formats: Vec<SheetConditionalFormat>,
}

impl Sheet {
    pub fn cell(&self, row: u32, col: u32) -> &CellValue {
        self.rows
            .get(&row)
            .and_then(|cells| cells.get(&col))
            .unwrap_or(&CellValue::Empty)
    }

    /// What the engine would show for the cell, before clipping. Conditional
    /// formatting rules overlay the stored style, highest priority first.
    pub fn cell_style(&self, row: u32, col: u32) -> CellVisualStyle {
        let mut style = self.styles.get(&(row, col)).copied().unwrap_or_default();
        if let Some(rule) = self.matching_conditional_format(row, col) {
            if let Some(fill) = rule.fill {
                style.fill = Some(fill);
            }
            if let Some(color) = rule.text_color {
                style.text_color = Some(color);
            }
            if rule.bold {
                style.bold = true;
            }
        }
        style
    }

    /// The highest-priority conditional format matching a cell, if any.
    pub fn matching_conditional_format(
        &self,
        row: u32,
        col: u32,
    ) -> Option<&SheetConditionalFormat> {
        self.conditional_formats
            .iter()
            .filter(|rule| rule.contains(row, col) && self.conditional_matches(rule, row, col))
            .min_by_key(|rule| rule.priority)
    }

    fn conditional_matches(&self, rule: &SheetConditionalFormat, row: u32, col: u32) -> bool {
        let number = self.cell_number(row, col);
        let first = rule.formulas.first().map(|value| value.trim());
        let second = rule.formulas.get(1).map(|value| value.trim());
        let formula_number = |text: Option<&str>| text.and_then(|text| text.parse::<f64>().ok());
        match rule.operator.as_str() {
            "greaterThan" => match (number, formula_number(first)) {
                (Some(cell), Some(bound)) => cell > bound,
                _ => false,
            },
            "lessThan" => match (number, formula_number(first)) {
                (Some(cell), Some(bound)) => cell < bound,
                _ => false,
            },
            "greaterThanOrEqual" => match (number, formula_number(first)) {
                (Some(cell), Some(bound)) => cell >= bound,
                _ => false,
            },
            "lessThanOrEqual" => match (number, formula_number(first)) {
                (Some(cell), Some(bound)) => cell <= bound,
                _ => false,
            },
            "between" => match (number, formula_number(first), formula_number(second)) {
                (Some(cell), Some(low), Some(high)) => {
                    cell >= low.min(high) && cell <= low.max(high)
                }
                _ => false,
            },
            "equal" | "notEqual" => {
                let equal = match (number, formula_number(first)) {
                    (Some(cell), Some(bound)) => (cell - bound).abs() < 1e-9,
                    _ => {
                        let text = self.cell_text(row, col);
                        let target = first.unwrap_or_default().trim_matches('"');
                        text.eq_ignore_ascii_case(target)
                    }
                };
                if rule.operator == "equal" {
                    equal
                } else {
                    !equal
                }
            }
            _ => false,
        }
    }

    fn cell_number(&self, row: u32, col: u32) -> Option<f64> {
        match self.cell(row, col) {
            CellValue::Number(value) => Some(*value),
            CellValue::Formula {
                cached: Some(value),
                ..
            } => Some(*value),
            _ => None,
        }
    }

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
    /// The hyperlink covering a cell, when there is one.
    pub fn hyperlink_at(&self, row: u32, col: u32) -> Option<&SheetHyperlink> {
        self.hyperlinks.iter().find(|link| link.contains(row, col))
    }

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
    format_clip: Option<betteroffice_xlsx::CapturedFormat>,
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
            format_clip: None,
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
            let mut styles: BTreeMap<(u32, u32), CellVisualStyle> = BTreeMap::new();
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
                if let Ok(formatting) = self.engine.selection_formatting(
                    SheetId(index as u32),
                    CellRange::new(EngineCellRef::new(row, col), EngineCellRef::new(row, col)),
                ) {
                    let visual = cell_visual_style(&formatting);
                    if visual != CellVisualStyle::default() {
                        styles.insert((row, col), visual);
                    }
                }
                sheet.max_row = sheet.max_row.max(row + 1);
                sheet.max_col = sheet.max_col.max(col + 1);
            }
            sheet.styles = styles;
            if let Ok(info) = self.engine.sheet_info_for(SheetId(index as u32)) {
                sheet.frozen_rows = info.frozen_rows;
                sheet.frozen_cols = info.frozen_cols;
            }
            sheet.defined_names = self
                .engine
                .model()
                .defined_names
                .iter()
                .map(|defined| DefinedNameInfo {
                    name: defined.name.clone(),
                    refers_to: defined.formula.clone(),
                    sheet: defined.local_sheet.map(|sheet| sheet.0 as usize),
                    hidden: defined.hidden,
                })
                .collect();
            for link in &exported.hyperlinks {
                let range = match &link.anchor {
                    XlsxAnchor::Cell { a1, .. } => {
                        parse_cell_ref(a1).map(|(row, col)| (row, col, row, col))
                    }
                    XlsxAnchor::Range { a1, .. } => parse_range(a1),
                    _ => None,
                };
                let Some((top, left, bottom, right)) = range else {
                    continue;
                };
                let Some(target) = link
                    .external_target
                    .clone()
                    .or_else(|| link.location.clone().map(|location| format!("#{location}")))
                else {
                    continue;
                };
                sheet.hyperlinks.push(SheetHyperlink {
                    top,
                    left,
                    bottom,
                    right,
                    target,
                    tooltip: link.tooltip.clone(),
                });
            }
            if let Some(model_sheet) = self.engine.model().sheets.get(index) {
                sheet.auto_filter = model_sheet.auto_filter.as_ref().map(|filter| {
                    (
                        filter.range.start.row,
                        filter.range.start.col,
                        filter.range.end.row,
                        filter.range.end.col,
                    )
                });
                for group in &model_sheet.conditional_formats {
                    let Some((top, left, bottom, right)) = parse_range(&group.sqref) else {
                        continue;
                    };
                    for rule in &group.rules {
                        if rule.rule_type != "cellIs" {
                            continue;
                        }
                        let Some(operator) = rule.operator.clone() else {
                            continue;
                        };
                        sheet.conditional_formats.push(SheetConditionalFormat {
                            id: rule.id.clone(),
                            top,
                            left,
                            bottom,
                            right,
                            operator,
                            formulas: rule.formulas.clone(),
                            priority: rule.priority,
                            fill: rule.format.fill.as_deref().and_then(parse_hex_color),
                            text_color: rule.format.font_color.as_deref().and_then(parse_hex_color),
                            bold: rule.format.bold.unwrap_or(false),
                        });
                    }
                }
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

    /// Enable an auto-filter on a selection, or remove it with None.
    pub fn set_auto_filter(
        &mut self,
        sheet: usize,
        range: Option<(u32, u32, u32, u32)>,
    ) -> Result<(), SheetError> {
        let range = match range {
            Some((top, left, bottom, right)) => {
                if top > bottom || left > right {
                    return Err(SheetError("筛选区域无效".to_owned()));
                }
                Some(CellRange::new(
                    EngineCellRef::new(top, left),
                    EngineCellRef::new(bottom, right),
                ))
            }
            None => None,
        };
        self.apply(vec![Op::SetAutoFilter {
            sheet: SheetId(sheet as u32),
            range,
        }])
    }

    /// Auto-filter range of a sheet, when one is set.
    pub fn auto_filter(&self, sheet: usize) -> Option<(u32, u32, u32, u32)> {
        self.sheets.get(sheet).and_then(|sheet| sheet.auto_filter)
    }

    /// Query all defined names from the workbook model, including hidden
    /// built-ins such as filter databases.
    pub fn defined_names(&self) -> Vec<DefinedNameInfo> {
        self.engine
            .model()
            .defined_names
            .iter()
            .map(|defined| DefinedNameInfo {
                name: defined.name.clone(),
                refers_to: defined.formula.clone(),
                sheet: defined.local_sheet.map(|sheet| sheet.0 as usize),
                hidden: defined.hidden,
            })
            .collect()
    }

    /// Define or replace a workbook- or sheet-scoped name referring to a formula
    /// or absolute range (for example Sheet1!$A$1:$B$4).
    pub fn define_name(
        &mut self,
        name: &str,
        refers_to: &str,
        sheet: Option<usize>,
    ) -> Result<(), SheetError> {
        let name = name.trim();
        let refers_to = refers_to.trim().trim_start_matches('=');
        if name.is_empty() {
            return Err(SheetError("名称不能为空".to_owned()));
        }
        if refers_to.is_empty() {
            return Err(SheetError("引用位置不能为空".to_owned()));
        }
        self.apply(vec![Op::SetDefinedName {
            name: name.to_owned(),
            refers_to: refers_to.to_owned(),
            scope: sheet.map(|sheet| SheetId(sheet as u32)),
            hidden: None,
        }])
    }

    /// Delete a workbook- or sheet-scoped defined name.
    pub fn delete_name(&mut self, name: &str, sheet: Option<usize>) -> Result<(), SheetError> {
        self.apply(vec![Op::DeleteDefinedName {
            name: name.to_owned(),
            scope: sheet.map(|sheet| SheetId(sheet as u32)),
        }])
    }

    /// Define a workbook-scoped name pointing at an absolute cell range on a sheet.
    #[allow(clippy::too_many_arguments)]
    pub fn define_range_name(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
        name: &str,
    ) -> Result<(), SheetError> {
        let sheet_name = self
            .sheets
            .get(sheet)
            .map(|data| data.name.clone())
            .ok_or_else(|| SheetError("工作表不存在".to_owned()))?;
        let reference = absolute_range_reference(&sheet_name, top, left, bottom, right);
        self.define_name(name, &reference, None)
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

    /// Set a row's height in points, or `None` to restore the default.
    pub fn set_row_height(
        &mut self,
        sheet: usize,
        row: u32,
        height: Option<f64>,
    ) -> Result<(), SheetError> {
        if let Some(height) = height {
            if !height.is_finite() || height <= 0.0 || height > 500.0 {
                return Err(SheetError("行高超出范围".to_owned()));
            }
        }
        self.apply(vec![Op::SetRowHeight {
            sheet: SheetId(sheet as u32),
            row,
            height,
        }])
    }

    /// Estimate column widths from the longest displayed text in each column,
    /// applying all selected columns as one undoable engine edit.
    pub fn autofit_columns(
        &mut self,
        sheet: usize,
        left: u32,
        right: u32,
    ) -> Result<(), SheetError> {
        if right < left {
            return Err(SheetError("列范围无效".to_owned()));
        }
        let Some(data) = self.sheets.get(sheet) else {
            return Err(SheetError("工作表不存在".to_owned()));
        };
        let rows = data.max_row.max(MIN_GRID_ROWS);
        let mut ops = Vec::new();
        for col in left..=right {
            let mut max_width = 0usize;
            for row in 0..rows {
                let text = data.cell_text(row, col);
                let width: usize = text
                    .chars()
                    .map(|ch| if ch.is_ascii() { 1 } else { 2 })
                    .sum();
                max_width = max_width.max(width);
            }
            let width = (max_width as f64 * 0.95 + 2.0).clamp(8.0, 80.0);
            ops.push(Op::SetColWidth {
                sheet: SheetId(sheet as u32),
                col,
                width: Some(width),
            });
        }
        self.apply(ops)
    }

    /// Set a column's width in character units, or `None` to restore the default.
    pub fn set_column_width(
        &mut self,
        sheet: usize,
        col: u32,
        width: Option<f64>,
    ) -> Result<(), SheetError> {
        if let Some(width) = width {
            if !width.is_finite() || width <= 0.0 || width > 255.0 {
                return Err(SheetError("列宽超出范围".to_owned()));
            }
        }
        self.apply(vec![Op::SetColWidth {
            sheet: SheetId(sheet as u32),
            col,
            width,
        }])
    }

    /// Copy the selection's first row down or first column right over the
    /// rest of the selection, translating relative formulas (one undo step).
    pub fn fill_selection(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
        direction: FillDirection,
    ) -> Result<(), SheetError> {
        let (source, destination) = match direction {
            FillDirection::Down => {
                if bottom <= top {
                    return Err(SheetError("请选择包含源行与下方目标行的区域".to_owned()));
                }
                (
                    Self::range(top, left, top, right),
                    Self::range(top, left, bottom, right),
                )
            }
            FillDirection::Right => {
                if right <= left {
                    return Err(SheetError("请选择包含源列与右侧目标列的区域".to_owned()));
                }
                (
                    Self::range(top, left, bottom, left),
                    Self::range(top, left, bottom, right),
                )
            }
        };
        self.engine
            .fill_range(
                SheetId(sheet as u32),
                source,
                destination,
                CalculationOptions::default(),
            )
            .map_err(|error| SheetError(error.to_string()))?;
        self.dirty = true;
        self.reload()
    }

    /// Sort rows `top..=bottom` by `key_col` within `left..=right`,
    /// moving each row's values, formulas (translating relative references),
    /// styles and blanks as one engine edit. Blanks stay last in both orders.
    /// Merged cells, hyperlinks and array formulas in the range are refused
    /// instead of being silently damaged.
    #[allow(clippy::too_many_arguments)]
    pub fn sort_range(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
        key_col: u32,
        order: SortOrder,
    ) -> Result<(), SheetError> {
        if top >= bottom {
            return Err(SheetError("排序区域至少需要两行".to_owned()));
        }
        if left > right || key_col < left || key_col > right {
            return Err(SheetError("排序列必须位于所选区域内".to_owned()));
        }
        let sheet_id = SheetId(sheet as u32);
        let range = Self::range(top, left, bottom, right);
        let (rows_states, order_rows) = {
            let model_sheet = self
                .engine
                .model()
                .sheet(sheet_id)
                .ok_or_else(|| SheetError("工作表不存在".to_owned()))?;
            if model_sheet
                .merges
                .iter()
                .any(|merge| merge.overlaps(&range))
            {
                return Err(SheetError("排序区域包含合并单元格".to_owned()));
            }
            if model_sheet
                .hyperlinks
                .iter()
                .any(|link| link.range.overlaps(&range))
            {
                return Err(SheetError("排序区域包含超链接".to_owned()));
            }
            if model_sheet
                .array_formulas()
                .any(|(_, spill)| spill.overlaps(&range))
            {
                return Err(SheetError("排序区域包含数组公式".to_owned()));
            }
            let cached_sheet = self
                .sheets
                .get(sheet)
                .ok_or_else(|| SheetError("工作表不存在".to_owned()))?;
            let row_count = (bottom - top + 1) as usize;
            let mut indices: Vec<usize> = (0..row_count).collect();
            let keys: Vec<CellValue> = indices
                .iter()
                .map(|offset| cached_sheet.cell(top + *offset as u32, key_col).clone())
                .collect();
            indices.sort_by(|&a, &b| {
                compare_sort_values(&keys[a], &keys[b], order).then_with(|| a.cmp(&b))
            });
            let sorted_rows: Vec<usize> = indices.clone();
            let mut states: Vec<((u32, u32), betteroffice_xlsx::CellState)> = Vec::new();
            for (dest_offset, &source_offset) in indices.iter().enumerate() {
                let dest_row = top + dest_offset as u32;
                let source_row = top + source_offset as u32;
                for col in left..=right {
                    let dest_at = EngineCellRef::new(dest_row, col);
                    let source_at = EngineCellRef::new(source_row, col);
                    let desired = match model_sheet.cell(source_at) {
                        Some(cell) => {
                            let mut state = betteroffice_xlsx::CellState::from(cell);
                            if let Some(formula) = &cell.formula {
                                state.formula = Some(
                                    betteroffice_xlsx::translate_formula(
                                        formula, source_at, dest_at,
                                    )
                                    .map_err(|error| {
                                        SheetError(format!("无法翻译公式：{error}"))
                                    })?,
                                );
                            }
                            state
                        }
                        None => betteroffice_xlsx::CellState::default(),
                    };
                    let current = model_sheet
                        .cell(dest_at)
                        .map(betteroffice_xlsx::CellState::from)
                        .unwrap_or_default();
                    if desired != current {
                        states.push(((dest_row, col), desired));
                    }
                }
            }
            (states, sorted_rows)
        };
        if order_rows.iter().enumerate().all(|(i, row)| i == *row) {
            return Ok(());
        }
        let ops = rows_states
            .into_iter()
            .map(|((row, col), cell)| Op::SetCell {
                sheet: sheet_id,
                at: EngineCellRef::new(row, col),
                cell,
            })
            .collect();
        self.apply(ops)
    }

    /// Capture the formatting of a rectangle for the format painter.
    pub fn copy_format(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
    ) -> Result<(), SheetError> {
        let captured = self
            .engine
            .capture_format(SheetId(sheet as u32), Self::range(top, left, bottom, right))
            .map_err(|error| SheetError(error.to_string()))?;
        self.format_clip = Some(captured);
        Ok(())
    }

    /// Apply the captured formatting to a rectangle, tiling as needed.
    pub fn apply_copied_format(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
    ) -> Result<(), SheetError> {
        let Some(format) = self.format_clip.clone() else {
            return Err(SheetError("请先复制单元格格式".to_owned()));
        };
        self.engine
            .apply_format(
                SheetId(sheet as u32),
                Self::range(top, left, bottom, right),
                format,
                CalculationOptions::default(),
            )
            .map_err(|error| SheetError(error.to_string()))?;
        self.dirty = true;
        self.reload()
    }

    /// Clear cell styles and reset number formats across a rectangle.
    pub fn clear_formatting(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
    ) -> Result<(), SheetError> {
        let sheet_id = SheetId(sheet as u32);
        let range = Self::range(top, left, bottom, right);
        let patch = StylePatch {
            clear: vec![
                StyleProperty::Bold,
                StyleProperty::Italic,
                StyleProperty::Strikethrough,
                StyleProperty::FontFamily,
                StyleProperty::FontSize,
                StyleProperty::TextColor,
                StyleProperty::FillColor,
                StyleProperty::Borders,
                StyleProperty::HorizontalAlignment,
                StyleProperty::VerticalAlignment,
                StyleProperty::TextWrapping,
            ],
            ..Default::default()
        };
        self.apply(vec![
            Op::PatchRangeStyle {
                sheet: sheet_id,
                range,
                patch,
            },
            Op::SetRangeNumberFormat {
                sheet: sheet_id,
                range,
                format: NumberFormatMutation::Automatic,
            },
        ])
    }

    /// Clear the format painter clipboard.
    pub fn clear_copied_format(&mut self) {
        self.format_clip = None;
    }

    /// Whether the format painter holds copied formatting.
    pub fn has_copied_format(&self) -> bool {
        self.format_clip.is_some()
    }

    /// The hyperlink covering a cell, when the cell has one.
    pub fn hyperlink_at(&self, sheet: usize, row: u32, col: u32) -> Option<&SheetHyperlink> {
        self.sheets.get(sheet)?.hyperlink_at(row, col)
    }

    /// Attach a hyperlink to a range of cells. Only http, https and mailto
    /// targets are accepted.
    pub fn set_hyperlink(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
        url: &str,
    ) -> Result<(), SheetError> {
        let target = url.trim();
        if !sheet_link_allowed(target) {
            return Err(SheetError(
                "链接地址需以 http://、https:// 或 mailto: 开头".to_owned(),
            ));
        }
        self.apply(vec![Op::SetHyperlink {
            sheet: SheetId(sheet as u32),
            hyperlink: Hyperlink {
                range: Self::range(top, left, bottom, right),
                external_target: Some(target.to_owned()),
                location: None,
                tooltip: None,
                display: None,
            },
        }])
    }

    /// Remove hyperlinks covering a range of cells.
    pub fn remove_hyperlink(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
    ) -> Result<(), SheetError> {
        self.apply(vec![Op::RemoveHyperlink {
            sheet: SheetId(sheet as u32),
            range: Self::range(top, left, bottom, right),
        }])
    }

    /// Add a cell-value conditional format rule over a range.
    #[allow(clippy::too_many_arguments)]
    pub fn add_conditional_format(
        &mut self,
        sheet: usize,
        top: u32,
        left: u32,
        bottom: u32,
        right: u32,
        operator: ConditionalOperator,
        values: &[&str],
        fill: Option<&str>,
        text_color: Option<&str>,
        bold: bool,
    ) -> Result<(), SheetError> {
        let expected = if operator.needs_two_values() { 2 } else { 1 };
        if values.len() != expected {
            return Err(SheetError(format!(
                "{}条件需要 {expected} 个比较值",
                operator.label()
            )));
        }
        let formulas: Vec<String> = values
            .iter()
            .map(|value| value.trim().trim_start_matches('=').to_owned())
            .collect();
        if formulas.iter().any(|value| value.is_empty()) {
            return Err(SheetError("条件值不能为空".to_owned()));
        }
        let format = DifferentialFormat {
            font_color: conditional_hex(text_color)?,
            bold: bold.then_some(true),
            italic: None,
            fill: conditional_hex(fill)?,
        };
        if format.fill.is_none() && format.font_color.is_none() && format.bold.is_none() {
            return Err(SheetError("条件格式至少指定一种样式".to_owned()));
        }
        self.apply(vec![Op::AddConditionalFormat {
            sheet: SheetId(sheet as u32),
            range: Self::range(top, left, bottom, right),
            kind: "cellIs".to_owned(),
            operator: Some(operator.as_str().to_owned()),
            formulas,
            format,
        }])
    }

    /// Remove one conditional format rule by engine id.
    pub fn remove_conditional_format(
        &mut self,
        sheet: usize,
        rule_id: &str,
    ) -> Result<(), SheetError> {
        let Some(model_sheet) = self.engine.model().sheets.get(sheet) else {
            return Err(SheetError("工作表不存在".to_owned()));
        };
        if !model_sheet
            .conditional_formats
            .iter()
            .flat_map(|group| group.rules.iter())
            .any(|rule| rule.id == rule_id)
        {
            return Err(SheetError("条件格式规则不存在".to_owned()));
        }
        self.apply(vec![Op::RemoveConditionalFormat {
            sheet: SheetId(sheet as u32),
            id: rule_id.to_owned(),
        }])
    }

    /// Remove every conditional format rule from a sheet.
    pub fn clear_conditional_formats(&mut self, sheet: usize) -> Result<(), SheetError> {
        let Some(model_sheet) = self.engine.model().sheets.get(sheet) else {
            return Err(SheetError("工作表不存在".to_owned()));
        };
        let ids: Vec<String> = model_sheet
            .conditional_formats
            .iter()
            .flat_map(|group| group.rules.iter().map(|rule| rule.id.clone()))
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        let sheet_id = SheetId(sheet as u32);
        self.apply(
            ids.into_iter()
                .map(|id| Op::RemoveConditionalFormat {
                    sheet: sheet_id,
                    id,
                })
                .collect(),
        )
    }

    /// Conditional format rules currently cached for a sheet.
    pub fn conditional_formats(&self, sheet: usize) -> &[SheetConditionalFormat] {
        self.sheets
            .get(sheet)
            .map(|data| data.conditional_formats.as_slice())
            .unwrap_or_default()
    }

    /// Total number of conditional format rules on a sheet, including rules
    /// whose operator this surface does not render.
    pub fn conditional_rule_count(&self, sheet: usize) -> usize {
        self.engine
            .model()
            .sheets
            .get(sheet)
            .map(|sheet| {
                sheet
                    .conditional_formats
                    .iter()
                    .map(|group| group.rules.len())
                    .sum()
            })
            .unwrap_or(0)
    }

    /// Append a worksheet, generating a unique default name when none is given.
    pub fn add_sheet(&mut self, name: Option<&str>) -> Result<usize, SheetError> {
        let name = match name.map(str::trim).filter(|name| !name.is_empty()) {
            Some(name) => name.to_owned(),
            None => {
                let mut ordinal = 1usize;
                loop {
                    let candidate = format!("Sheet{ordinal}");
                    if !self
                        .sheets
                        .iter()
                        .any(|sheet| sheet.name.eq_ignore_ascii_case(&candidate))
                    {
                        break candidate;
                    }
                    ordinal += 1;
                }
            }
        };
        if name.chars().count() > 31 {
            return Err(SheetError("工作表名称不能超过 31 个字符".to_owned()));
        }
        if name.contains([':', '\\', '/', '?', '*', '[', ']']) {
            return Err(SheetError("工作表名称包含不允许的字符".to_owned()));
        }
        if self
            .sheets
            .iter()
            .any(|sheet| sheet.name.eq_ignore_ascii_case(&name))
        {
            return Err(SheetError("工作表名称已存在".to_owned()));
        }
        let index = self.sheets.len();
        self.apply(vec![Op::AddSheet { index, name }])?;
        Ok(index)
    }

    /// Rename an existing worksheet.
    pub fn rename_sheet(&mut self, sheet: usize, name: &str) -> Result<(), SheetError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(SheetError("工作表名称不能为空".to_owned()));
        }
        if name.chars().count() > 31 {
            return Err(SheetError("工作表名称不能超过 31 个字符".to_owned()));
        }
        if name.contains([':', '\\', '/', '?', '*', '[', ']']) {
            return Err(SheetError("工作表名称包含不允许的字符".to_owned()));
        }
        if self
            .sheets
            .iter()
            .enumerate()
            .any(|(index, item)| index != sheet && item.name.eq_ignore_ascii_case(name))
        {
            return Err(SheetError("工作表名称已存在".to_owned()));
        }
        self.apply(vec![Op::RenameSheet {
            sheet: SheetId(sheet as u32),
            name: name.to_owned(),
        }])
    }

    /// Delete a worksheet, keeping at least one sheet in the workbook.
    pub fn delete_sheet(&mut self, sheet: usize) -> Result<(), SheetError> {
        if self.sheets.len() <= 1 {
            return Err(SheetError("工作簿至少保留一个工作表".to_owned()));
        }
        if sheet >= self.sheets.len() {
            return Err(SheetError("工作表不存在".to_owned()));
        }
        self.apply(vec![Op::RemoveSheet { index: sheet }])
    }

    /// Move a worksheet to another tab position.
    pub fn move_sheet(&mut self, from: usize, to: usize) -> Result<(), SheetError> {
        if from >= self.sheets.len() || to >= self.sheets.len() {
            return Err(SheetError("工作表不存在".to_owned()));
        }
        if from == to {
            return Ok(());
        }
        self.apply(vec![Op::MoveSheet { from, to }])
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

    /// Clear the dirty flag after the host has persisted the workbook.
    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    /// Search formatted cell text across every sheet, case-insensitively.
    /// Returns `(sheet index, row, column)` addresses in engine order.
    pub fn search_text(&self, query: &str) -> Vec<(usize, u32, u32)> {
        self.search_text_case(query, false)
    }

    /// Search formatted cell text with an explicit case-sensitivity setting.
    pub fn search_text_case(&self, query: &str, case_sensitive: bool) -> Vec<(usize, u32, u32)> {
        self.engine
            .search_text(query, case_sensitive, Some(500))
            .into_iter()
            .map(|found| {
                (
                    found.address.sheet.0 as usize,
                    found.address.cell.row,
                    found.address.cell.col,
                )
            })
            .collect()
    }

    /// Replace matching text cells across every sheet (formula cells are
    /// skipped). Returns the number of occurrences replaced.
    pub fn replace_all(&mut self, query: &str, replacement: &str) -> Result<usize, SheetError> {
        self.replace_all_case(query, replacement, false)
    }

    /// Replace matching text cells across every sheet with case sensitivity control.
    pub fn replace_all_case(
        &mut self,
        query: &str,
        replacement: &str,
        case_sensitive: bool,
    ) -> Result<usize, SheetError> {
        if query.trim().is_empty() {
            return Err(SheetError("查找内容不能为空".to_owned()));
        }
        let mut pending: Vec<ReplacementBatch> = Vec::new();
        let mut total = 0usize;
        for sheet_index in 0..self.sheets.len() {
            let Some(sheet) = self.sheets.get(sheet_index) else {
                continue;
            };
            let mut edits = Vec::new();
            for (row, col) in sheet.used_cell_addresses() {
                if !matches!(sheet.cell(row, col), CellValue::Text(_)) {
                    continue;
                }
                let input = self.cell_input(sheet_index, row, col);
                let (updated, count) =
                    replace_text(&input, query, replacement, true, case_sensitive);
                if count > 0 {
                    edits.push((row, col, updated));
                    total += count;
                }
            }
            if !edits.is_empty() {
                pending.push((sheet_index, edits));
            }
        }
        for (sheet_index, edits) in pending {
            self.edit_cells(sheet_index, &edits)?;
        }
        Ok(total)
    }

    /// Replace text in one text cell, case-insensitively.
    pub fn replace_in_cell(
        &mut self,
        sheet: usize,
        row: u32,
        col: u32,
        query: &str,
        replacement: &str,
        all: bool,
    ) -> Result<usize, SheetError> {
        self.replace_in_cell_case(sheet, row, col, query, replacement, all, false)
    }

    /// Replace text in one text cell with case sensitivity control.
    #[allow(clippy::too_many_arguments)]
    pub fn replace_in_cell_case(
        &mut self,
        sheet: usize,
        row: u32,
        col: u32,
        query: &str,
        replacement: &str,
        all: bool,
        case_sensitive: bool,
    ) -> Result<usize, SheetError> {
        if query.trim().is_empty() {
            return Err(SheetError("查找内容不能为空".to_owned()));
        }
        let Some(data) = self.sheets.get(sheet) else {
            return Err(SheetError("工作表不存在".to_owned()));
        };
        if !matches!(data.cell(row, col), CellValue::Text(_)) {
            return Ok(0);
        }
        let input = self.cell_input(sheet, row, col);
        let (updated, count) = replace_text(&input, query, replacement, all, case_sensitive);
        if count == 0 {
            return Ok(0);
        }
        self.edit_cells(sheet, &[(row, col, updated)])?;
        Ok(count)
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
    search_open: bool,
    search_query: String,
    search_hits: Vec<(usize, u32, u32)>,
    search_index: usize,
    search_focus: bool,
    search_case_sensitive: bool,
    replace_with: String,
    replace_status: Option<String>,
    hyperlink_open: bool,
    hyperlink_text: String,
    hyperlink_url: String,
    hyperlink_status: Option<String>,
    sheet_rename_open: bool,
    sheet_rename_name: String,
    sheet_rename_focus: bool,
    conditional_open: bool,
    conditional_operator: ConditionalOperator,
    conditional_value: String,
    conditional_value2: String,
    conditional_color: u8,
    conditional_status: Option<String>,
    names_open: bool,
    name_draft: String,
    name_status: Option<String>,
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
            search_open: false,
            search_query: String::new(),
            search_hits: Vec::new(),
            search_index: 0,
            search_focus: false,
            search_case_sensitive: false,
            replace_with: String::new(),
            replace_status: None,
            hyperlink_open: false,
            hyperlink_text: String::new(),
            hyperlink_url: String::new(),
            hyperlink_status: None,
            sheet_rename_open: false,
            sheet_rename_name: String::new(),
            sheet_rename_focus: false,
            conditional_open: false,
            conditional_operator: ConditionalOperator::GreaterThan,
            conditional_value: String::new(),
            conditional_value2: String::new(),
            conditional_color: 0,
            conditional_status: None,
            names_open: false,
            name_draft: String::new(),
            name_status: None,
        }
    }

    /// Read-only workbook chrome: sheet tabs, selection and copy remain,
    /// while formatting, formula editing and cell mutation are disabled.
    pub fn read_only(mut self) -> Self {
        self.set_read_only(true);
        self
    }

    /// Switch between read-only preview and editable mode (reveals the
    /// formatting ribbon and formula bar when editable).
    pub fn set_read_only(&mut self, read_only: bool) {
        if read_only {
            self.meta.save_policy = SavePolicy::ReadOnly;
            self.meta.capabilities.edit = false;
            self.meta.capabilities.save = false;
            self.meta.capabilities.save_copy = false;
            self.editing = None;
            self.hyperlink_open = false;
            self.sheet_rename_open = false;
            self.conditional_open = false;
            self.names_open = false;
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

    /// Clear the dirty flag after the host has persisted the workbook.
    pub fn mark_clean(&mut self) {
        self.workbook.mark_clean();
        self.meta.dirty = false;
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

    /// Select a rectangular block of cells, anchoring at its top-left corner.
    pub fn select_range(&mut self, top: u32, left: u32, bottom: u32, right: u32) {
        self.anchor = (top.min(bottom), left.min(right));
        self.selected = (top.max(bottom), left.max(right));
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

    /// Copy the selected rectangle's formatting to the format painter.
    pub fn copy_selection_format(&mut self) -> Result<(), SheetError> {
        self.commit();
        let (top, left, bottom, right) = self.selection();
        let sheet = self.active_sheet;
        self.workbook.copy_format(sheet, top, left, bottom, right)
    }

    /// Apply the format painter clipboard to the selected rectangle.
    pub fn apply_copied_format_to_selection(&mut self) -> Result<(), SheetError> {
        self.commit();
        let (top, left, bottom, right) = self.selection();
        let sheet = self.active_sheet;
        self.workbook
            .apply_copied_format(sheet, top, left, bottom, right)
    }

    /// Clear cell styles and number formats across the selection.
    pub fn clear_selection_format(&mut self) -> Result<(), SheetError> {
        self.commit();
        let (top, left, bottom, right) = self.selection();
        let sheet = self.active_sheet;
        self.workbook
            .clear_formatting(sheet, top, left, bottom, right)
    }

    /// Clear the format painter clipboard.
    pub fn clear_copied_format(&mut self) {
        self.workbook.clear_copied_format();
    }

    /// Whether the format painter clipboard holds a copied format.
    pub fn has_copied_format(&self) -> bool {
        self.workbook.has_copied_format()
    }

    /// Sort the selected rows by the active cell's column.
    pub fn sort_selection(&mut self, order: SortOrder) -> Result<(), SheetError> {
        self.commit();
        let (top, left, bottom, right) = self.selection();
        let key_col = self.selected.1.clamp(left, right);
        let sheet = self.active_sheet;
        self.workbook
            .sort_range(sheet, top, left, bottom, right, key_col, order)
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
        self.refresh_search();
    }

    /// Whether the find bar is open.
    pub fn search_open(&self) -> bool {
        self.search_open
    }

    /// The current find query.
    pub fn search(&self) -> &str {
        &self.search_query
    }

    /// Number of matching cells across the workbook.
    pub fn search_hits(&self) -> usize {
        self.search_hits.len()
    }

    /// Zero-based index of the selected match.
    pub fn search_index(&self) -> usize {
        self.search_index
    }

    /// Whether find / replace currently distinguishes letter case.
    pub fn search_case_sensitive(&self) -> bool {
        self.search_case_sensitive
    }

    /// Toggle case-sensitive find / replace and refresh matches.
    pub fn set_search_case_sensitive(&mut self, case_sensitive: bool) {
        if self.search_case_sensitive == case_sensitive {
            return;
        }
        self.search_case_sensitive = case_sensitive;
        self.refresh_search();
        self.search_index = self
            .search_index
            .min(self.search_hits.len().saturating_sub(1));
        if let Some((sheet, row, col)) = self.search_hits.get(self.search_index).copied() {
            self.focus_search_hit(sheet, row, col);
        }
    }

    /// Open the find bar and focus its input.
    pub fn open_search(&mut self) {
        self.search_open = true;
        self.search_focus = true;
    }

    /// Update the find query and jump to its first match.
    pub fn set_search(&mut self, query: impl Into<String>) {
        self.search_query = query.into();
        self.search_hits = self
            .workbook
            .search_text_case(&self.search_query, self.search_case_sensitive);
        self.search_index = 0;
        if let Some((sheet, row, col)) = self.search_hits.first().copied() {
            self.focus_search_hit(sheet, row, col);
        }
    }

    /// Jump to the next matching cell, wrapping at the end.
    pub fn next_search_hit(&mut self) {
        if self.search_hits.is_empty() {
            return;
        }
        self.search_index = (self.search_index + 1) % self.search_hits.len();
        let (sheet, row, col) = self.search_hits[self.search_index];
        self.focus_search_hit(sheet, row, col);
    }

    /// Jump to the previous matching cell, wrapping at the start.
    pub fn prev_search_hit(&mut self) {
        if self.search_hits.is_empty() {
            return;
        }
        self.search_index = if self.search_index == 0 {
            self.search_hits.len() - 1
        } else {
            self.search_index - 1
        };
        let (sheet, row, col) = self.search_hits[self.search_index];
        self.focus_search_hit(sheet, row, col);
    }

    fn refresh_search(&mut self) {
        if self.search_query.is_empty() {
            self.search_hits.clear();
            self.search_index = 0;
            return;
        }
        let active = self.search_hits.get(self.search_index).copied();
        self.search_hits = self
            .workbook
            .search_text_case(&self.search_query, self.search_case_sensitive);
        self.search_index = active
            .and_then(|hit| self.search_hits.iter().position(|item| *item == hit))
            .unwrap_or(0);
    }

    fn focus_search_hit(&mut self, sheet: usize, row: u32, col: u32) {
        self.commit();
        if sheet < self.workbook.sheet_count() {
            self.active_sheet = sheet;
        }
        self.selected = (row, col);
        self.anchor = (row, col);
        self.scroll_to = Some((row, col));
        self.error = None;
    }

    /// The edited workbook as the engine saves it.
    pub fn save_bytes(&self) -> Result<Vec<u8>, SheetError> {
        self.workbook.save_bytes()
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.handle_shortcuts(ui);
        let theme = theme(ui.ctx());
        let mut sheet_action = None;
        let mut format_action: Option<FormatAction> = None;
        let editable = self.editable();
        let can_delete_sheet = self.workbook.sheet_count() > 1;
        let active_sheet = self.active_sheet;
        let sheet_count = self.workbook.sheet_count();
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
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if IconButton::new(Icon::Search, "查找")
                            .selected(self.search_open)
                            .show(ui)
                            .clicked()
                        {
                            if self.search_open {
                                self.search_open = false;
                            } else {
                                self.open_search();
                            }
                        }
                        if editable {
                            MenuButton::new("工作表")
                                .icon(Icon::List)
                                .icon_only(true)
                                .show(ui, |ui| {
                                    if menu_item(ui, "新建工作表", None, None, false).clicked()
                                    {
                                        sheet_action = Some(SheetAction::Add);
                                    }
                                    if menu_item(ui, "重命名当前表", None, None, false).clicked()
                                    {
                                        sheet_action = Some(SheetAction::Rename);
                                    }
                                    if menu_item(ui, "向左移动", None, None, active_sheet == 0)
                                        .clicked()
                                        && active_sheet > 0
                                    {
                                        sheet_action = Some(SheetAction::MoveLeft);
                                    }
                                    if menu_item(
                                        ui,
                                        "向右移动",
                                        None,
                                        None,
                                        active_sheet + 1 >= sheet_count,
                                    )
                                    .clicked()
                                        && active_sheet + 1 < sheet_count
                                    {
                                        sheet_action = Some(SheetAction::MoveRight);
                                    }
                                    ui.separator();
                                    if menu_item(ui, "删除当前表", None, None, !can_delete_sheet)
                                        .clicked()
                                        && can_delete_sheet
                                    {
                                        sheet_action = Some(SheetAction::Delete);
                                    }
                                    ui.separator();
                                    if menu_item(ui, "命名区域…", None, None, false).clicked()
                                    {
                                        sheet_action = Some(SheetAction::Names);
                                    }
                                });
                        }
                        if editable {
                            MenuButton::new("格式刷")
                                .icon(Icon::Palette)
                                .icon_only(true)
                                .show(ui, |ui| {
                                    if menu_item(ui, "复制选区格式", None, None, false).clicked()
                                    {
                                        format_action = Some(FormatAction::Copy);
                                    }
                                    let has_clip = self.workbook.has_copied_format();
                                    if menu_item(ui, "应用到选区", None, None, !has_clip).clicked()
                                        && has_clip
                                    {
                                        format_action = Some(FormatAction::Paste);
                                    }
                                    ui.separator();
                                    if menu_item(ui, "清除格式剪贴板", None, None, !has_clip)
                                        .clicked()
                                        && has_clip
                                    {
                                        format_action = Some(FormatAction::Clear);
                                    }
                                    ui.separator();
                                    if menu_item(ui, "清除选区格式", None, None, false).clicked()
                                    {
                                        format_action = Some(FormatAction::ClearFormatting);
                                    }
                                });
                        }
                    });
                });
            });

        if let Some(action) = format_action {
            let result = match action {
                FormatAction::Copy => self.copy_selection_format(),
                FormatAction::Paste => self.apply_copied_format_to_selection(),
                FormatAction::Clear => {
                    self.clear_copied_format();
                    Ok(())
                }
                FormatAction::ClearFormatting => self.clear_selection_format(),
            };
            match result {
                Ok(()) => self.error = None,
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if let Some(action) = sheet_action {
            self.apply_sheet_action(action);
        }
        if self.sheet_rename_open {
            self.show_sheet_rename_bar(ui);
        }
        if self.search_open {
            self.show_search_bar(ui);
        }
        if self.hyperlink_open && self.editable() {
            self.show_hyperlink_bar(ui);
        }
        if self.conditional_open && self.editable() {
            self.show_conditional_bar(ui);
        }
        if self.names_open && self.editable() {
            self.show_names_bar(ui);
        }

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
                        ui.label(
                            RichText::new(error)
                                .font(theme.small_font())
                                .color(theme.palette.danger),
                        );
                        if ui.small_button("关闭").clicked() {
                            self.error = None;
                        }
                    });
                });
        }

        self.show_grid(ui);
    }

    fn apply_sheet_action(&mut self, action: SheetAction) {
        if !self.editable() {
            return;
        }
        self.commit();
        match action {
            SheetAction::Add => match self.workbook.add_sheet(None) {
                Ok(index) => {
                    self.active_sheet = index;
                    self.selected = (0, 0);
                    self.anchor = (0, 0);
                    self.error = None;
                }
                Err(error) => self.error = Some(error.to_string()),
            },
            SheetAction::Rename => {
                if let Some(sheet) = self.workbook.sheet(self.active_sheet) {
                    self.sheet_rename_name = sheet.name.clone();
                }
                self.sheet_rename_open = true;
                self.sheet_rename_focus = true;
            }
            SheetAction::Names => {
                self.names_open = true;
                self.name_draft.clear();
                self.name_status = None;
            }
            SheetAction::MoveLeft if self.active_sheet > 0 => {
                let from = self.active_sheet;
                match self.workbook.move_sheet(from, from - 1) {
                    Ok(()) => {
                        self.active_sheet = from - 1;
                        self.selected = (0, 0);
                        self.anchor = (0, 0);
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            SheetAction::MoveRight if self.active_sheet + 1 < self.workbook.sheet_count() => {
                let from = self.active_sheet;
                match self.workbook.move_sheet(from, from + 1) {
                    Ok(()) => {
                        self.active_sheet = from + 1;
                        self.selected = (0, 0);
                        self.anchor = (0, 0);
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            SheetAction::Delete => {
                let index = self.active_sheet;
                match self.workbook.delete_sheet(index) {
                    Ok(()) => {
                        self.active_sheet =
                            index.min(self.workbook.sheet_count().saturating_sub(1));
                        self.selected = (0, 0);
                        self.anchor = (0, 0);
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            _ => {}
        }
    }

    fn show_sheet_rename_bar(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let mut name = std::mem::take(&mut self.sheet_rename_name);
        let mut rename = false;
        let mut close = false;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let response = TextInput::new(&mut name)
                        .placeholder("工作表名称")
                        .accessible_name("工作表名称")
                        .width(180.0)
                        .show(ui);
                    if self.sheet_rename_focus {
                        response.request_focus();
                        self.sheet_rename_focus = false;
                    }
                    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
                    let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
                    if (enter && response.has_focus()) || (escape && response.has_focus()) {
                        if enter {
                            rename = true;
                        } else {
                            close = true;
                        }
                    }
                    if Button::new("重命名")
                        .size(ControlSize::Small)
                        .enabled(!name.trim().is_empty())
                        .show(ui)
                        .clicked()
                    {
                        rename = true;
                    }
                    if IconButton::new(Icon::Close, "关闭重命名")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
        self.sheet_rename_name = name;
        if rename {
            self.commit();
            let sheet = self.active_sheet;
            match self.workbook.rename_sheet(sheet, &self.sheet_rename_name) {
                Ok(()) => {
                    self.sheet_rename_open = false;
                    self.sheet_rename_name.clear();
                    self.error = None;
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if close {
            self.sheet_rename_open = false;
        }
    }

    fn show_names_bar(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let sheet = self.active_sheet;
        let (top, left, bottom, right) = self.selection();
        let names: Vec<DefinedNameInfo> = self
            .workbook
            .defined_names()
            .into_iter()
            .filter(|name| !name.hidden)
            .collect();
        let mut draft = std::mem::take(&mut self.name_draft);
        let status = self.name_status.clone();
        let mut apply = false;
        let mut delete_name: Option<(String, Option<usize>)> = None;
        let mut close = false;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("命名区域")
                            .font(theme.small_font())
                            .color(theme.palette.label_secondary),
                    );
                    TextInput::new(&mut draft)
                        .placeholder("名称（如 Sales）")
                        .accessible_name("区域名称")
                        .width(180.0)
                        .show(ui);
                    if Button::new("定义选区名称")
                        .size(ControlSize::Small)
                        .enabled(!draft.trim().is_empty())
                        .show(ui)
                        .clicked()
                    {
                        apply = true;
                    }
                    if IconButton::new(Icon::Close, "关闭命名区域")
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
                if !names.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for name in &names {
                            let scope = name
                                .sheet
                                .and_then(|index| self.workbook.sheet(index))
                                .map(|sheet| format!("（{}）", sheet.name))
                                .unwrap_or_default();
                            ui.label(
                                RichText::new(format!("{}{scope} → {}", name.name, name.refers_to))
                                    .font(theme.small_font())
                                    .color(theme.palette.label_tertiary),
                            );
                            let delete_label = format!("删除名称：{}", name.name);
                            if IconButton::new(Icon::Trash, &delete_label)
                                .size(ControlSize::Small)
                                .show(ui)
                                .clicked()
                            {
                                delete_name = Some((name.name.clone(), name.sheet));
                            }
                        }
                    });
                }
            });
        self.name_draft = draft;
        if let Some((name, scope)) = delete_name {
            match self.workbook.delete_name(&name, scope) {
                Ok(()) => self.name_status = Some(format!("已删除名称 {name}")),
                Err(error) => self.name_status = Some(error.to_string()),
            }
        } else if apply {
            let name = self.name_draft.trim().to_owned();
            match self
                .workbook
                .define_range_name(sheet, top, left, bottom, right, &name)
            {
                Ok(()) => {
                    self.name_draft.clear();
                    self.name_status = Some(format!("已定义名称 {name}"));
                }
                Err(error) => self.name_status = Some(error.to_string()),
            }
        }
        if close {
            self.names_open = false;
            self.name_draft.clear();
            self.name_status = None;
        }
    }

    fn show_conditional_bar(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let mut operator = self.conditional_operator;
        let mut value = std::mem::take(&mut self.conditional_value);
        let mut value2 = std::mem::take(&mut self.conditional_value2);
        let mut color_index = self.conditional_color;
        let status = self.conditional_status.clone();
        let sheet = self.active_sheet;
        let has_rules = self.workbook.conditional_rule_count(sheet) > 0;
        let rules: Vec<SheetConditionalFormat> = self.workbook.conditional_formats(sheet).to_vec();
        let mut apply = false;
        let mut clear = false;
        let mut delete_rule: Option<String> = None;
        let mut close = false;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    MenuButton::new(operator.label())
                        .icon(Icon::Sliders)
                        .show(ui, |ui| {
                            for option in [
                                ConditionalOperator::GreaterThan,
                                ConditionalOperator::LessThan,
                                ConditionalOperator::GreaterThanOrEqual,
                                ConditionalOperator::LessThanOrEqual,
                                ConditionalOperator::Equal,
                                ConditionalOperator::NotEqual,
                                ConditionalOperator::Between,
                            ] {
                                if menu_item(ui, option.label(), None, None, false).clicked() {
                                    operator = option;
                                }
                            }
                        });
                    TextInput::new(&mut value)
                        .placeholder("条件值")
                        .accessible_name("条件值")
                        .width(88.0)
                        .show(ui);
                    if operator.needs_two_values() {
                        TextInput::new(&mut value2)
                            .placeholder("条件值 2")
                            .accessible_name("条件值 2")
                            .width(88.0)
                            .show(ui);
                    }
                    MenuButton::new(color_label(color_index))
                        .icon(Icon::Palette)
                        .show(ui, |ui| {
                            for (index, label) in
                                [(0u8, "绿色"), (1, "红色"), (2, "黄色"), (3, "蓝色")]
                            {
                                if menu_item(ui, label, None, None, false).clicked() {
                                    color_index = index;
                                }
                            }
                        });
                    let ready = !value.trim().is_empty()
                        && (!operator.needs_two_values() || !value2.trim().is_empty());
                    if Button::new("应用条件格式")
                        .size(ControlSize::Small)
                        .enabled(ready)
                        .show(ui)
                        .clicked()
                    {
                        apply = true;
                    }
                    if Button::new("清除规则")
                        .size(ControlSize::Small)
                        .enabled(has_rules)
                        .show(ui)
                        .clicked()
                    {
                        clear = true;
                    }
                    if IconButton::new(Icon::Close, "关闭条件格式")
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
                if !rules.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (index, rule) in rules.iter().enumerate() {
                            let range = if (rule.top, rule.left) == (rule.bottom, rule.right) {
                                format_cell_ref(rule.top, rule.left)
                            } else {
                                format!(
                                    "{}:{}",
                                    format_cell_ref(rule.top, rule.left),
                                    format_cell_ref(rule.bottom, rule.right)
                                )
                            };
                            let operator = match rule.operator.as_str() {
                                "greaterThan" => "大于",
                                "lessThan" => "小于",
                                "greaterThanOrEqual" => "大于等于",
                                "lessThanOrEqual" => "小于等于",
                                "equal" => "等于",
                                "notEqual" => "不等于",
                                "between" => "介于",
                                _ => rule.operator.as_str(),
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{} {}（{range}）",
                                    operator,
                                    rule.formulas.join("、")
                                ))
                                .font(theme.small_font())
                                .color(theme.palette.label_tertiary),
                            );
                            let delete_label = format!("删除条件格式：{}", index + 1);
                            if IconButton::new(Icon::Trash, &delete_label)
                                .size(ControlSize::Small)
                                .show(ui)
                                .clicked()
                            {
                                delete_rule = Some(rule.id.clone());
                            }
                        }
                    });
                }
            });
        self.conditional_operator = operator;
        self.conditional_value = value;
        self.conditional_value2 = value2;
        self.conditional_color = color_index;
        if apply {
            let (fill, text) = match color_index {
                0 => (
                    fill_hex(theme.palette.success_surface),
                    fill_hex(theme.palette.success),
                ),
                1 => (
                    fill_hex(theme.palette.danger_surface),
                    fill_hex(theme.palette.danger),
                ),
                2 => (
                    fill_hex(theme.palette.warning_surface),
                    fill_hex(theme.palette.warning),
                ),
                _ => (
                    fill_hex(theme.palette.accent_tint),
                    fill_hex(theme.palette.accent),
                ),
            };
            let (top, left, bottom, right) = self.selection();
            let values: Vec<&str> = if operator.needs_two_values() {
                vec![
                    self.conditional_value.trim(),
                    self.conditional_value2.trim(),
                ]
            } else {
                vec![self.conditional_value.trim()]
            };
            match self.workbook.add_conditional_format(
                sheet,
                top,
                left,
                bottom,
                right,
                operator,
                &values,
                Some(&fill),
                Some(&text),
                true,
            ) {
                Ok(()) => {
                    self.error = None;
                    self.conditional_status = Some("已应用条件格式".to_owned());
                }
                Err(error) => self.conditional_status = Some(error.to_string()),
            }
        }
        if let Some(rule_id) = delete_rule {
            match self.workbook.remove_conditional_format(sheet, &rule_id) {
                Ok(()) => {
                    self.error = None;
                    self.conditional_status = Some("已删除条件格式".to_owned());
                }
                Err(error) => self.conditional_status = Some(error.to_string()),
            }
        }
        if clear {
            match self.workbook.clear_conditional_formats(sheet) {
                Ok(()) => {
                    self.error = None;
                    self.conditional_status = Some("已清除条件格式".to_owned());
                }
                Err(error) => self.conditional_status = Some(error.to_string()),
            }
        }
        if close {
            self.conditional_open = false;
            self.conditional_status = None;
        }
    }

    fn show_hyperlink_bar(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let mut text = std::mem::take(&mut self.hyperlink_text);
        let mut url = std::mem::take(&mut self.hyperlink_url);
        let status = self.hyperlink_status.clone();
        let sheet = self.active_sheet;
        let (top, left, bottom, right) = self.selection();
        let has_link = self.workbook.hyperlink_at(sheet, top, left).is_some();
        let mut insert = false;
        let mut remove = false;
        let mut close = false;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    TextInput::new(&mut text)
                        .placeholder("链接文字（可选）")
                        .accessible_name("链接文字")
                        .width(150.0)
                        .show(ui);
                    TextInput::new(&mut url)
                        .placeholder("https://…")
                        .accessible_name("链接地址")
                        .width(220.0)
                        .show(ui);
                    if Button::new("插入链接")
                        .size(ControlSize::Small)
                        .enabled(!url.trim().is_empty())
                        .show(ui)
                        .clicked()
                    {
                        insert = true;
                    }
                    if Button::new("移除链接")
                        .size(ControlSize::Small)
                        .enabled(has_link)
                        .show(ui)
                        .clicked()
                    {
                        remove = true;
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
            self.commit();
            let label = self.hyperlink_text.trim().to_owned();
            let target = self.hyperlink_url.trim().to_owned();
            let result = (|| -> Result<(), SheetError> {
                if !label.is_empty() {
                    self.workbook.edit_cell(sheet, top, left, &label)?;
                }
                self.workbook
                    .set_hyperlink(sheet, top, left, bottom, right, &target)
            })();
            match result {
                Ok(()) => {
                    self.error = None;
                    self.hyperlink_status = Some("已插入链接（⌘ 点击打开）".to_owned());
                    self.hyperlink_text.clear();
                    self.hyperlink_url.clear();
                }
                Err(error) => self.hyperlink_status = Some(error.to_string()),
            }
        }
        if remove {
            match self
                .workbook
                .remove_hyperlink(sheet, top, left, bottom, right)
            {
                Ok(()) => {
                    self.error = None;
                    self.hyperlink_status = Some("已移除链接".to_owned());
                }
                Err(error) => self.hyperlink_status = Some(error.to_string()),
            }
        }
        if close {
            self.hyperlink_open = false;
        }
    }

    /// The find bar: query, match count and previous / next navigation.
    fn show_search_bar(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let mut query = self.search_query.clone();
        let mut replace_with = std::mem::take(&mut self.replace_with);
        let status = self.replace_status.clone();
        let mut query_changed = false;
        let mut case_sensitive = self.search_case_sensitive;
        let mut next = false;
        let mut previous = false;
        let mut replace_current = false;
        let mut replace_all = false;
        let mut close = false;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let response = TextInput::new(&mut query)
                        .placeholder("查找单元格…")
                        .accessible_name("查找单元格")
                        .icon(Icon::Search)
                        .width(200.0)
                        .show(ui);
                    if self.search_focus {
                        response.request_focus();
                        self.search_focus = false;
                    }
                    if response.changed() {
                        query_changed = true;
                    }
                    let (enter, escape, shift) = ui.input(|input| {
                        (
                            input.key_pressed(egui::Key::Enter),
                            input.key_pressed(egui::Key::Escape),
                            input.modifiers.shift,
                        )
                    });
                    if enter && response.has_focus() {
                        if shift {
                            previous = true;
                        } else {
                            next = true;
                        }
                    }
                    if escape {
                        close = true;
                    }
                    if !query.is_empty() {
                        let label = if self.search_query != query || self.search_hits.is_empty() {
                            "无匹配".to_owned()
                        } else {
                            format!("{}/{}", self.search_index + 1, self.search_hits.len())
                        };
                        ui.label(
                            RichText::new(label)
                                .font(theme.small_font())
                                .color(theme.palette.label_tertiary),
                        );
                    }
                    let can_navigate = !self.search_hits.is_empty() && !query_changed;
                    if IconButton::new(Icon::ChevronLeft, "上一个匹配")
                        .size(ControlSize::Small)
                        .enabled(can_navigate)
                        .show(ui)
                        .clicked()
                    {
                        previous = true;
                    }
                    if IconButton::new(Icon::ChevronRight, "下一个匹配")
                        .size(ControlSize::Small)
                        .enabled(can_navigate)
                        .show(ui)
                        .clicked()
                    {
                        next = true;
                    }
                    if Button::new("区分大小写")
                        .size(ControlSize::Small)
                        .selected(case_sensitive)
                        .show(ui)
                        .clicked()
                    {
                        case_sensitive = !case_sensitive;
                    }
                    ui.separator();
                    TextInput::new(&mut replace_with)
                        .placeholder("替换为…")
                        .accessible_name("替换为")
                        .width(170.0)
                        .show(ui);
                    let can_replace = !query.trim().is_empty();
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
                    if IconButton::new(Icon::Close, "关闭查找")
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
        self.replace_with = replace_with;
        let case_changed = case_sensitive != self.search_case_sensitive;
        if case_changed {
            self.search_case_sensitive = case_sensitive;
        }
        if query_changed {
            self.set_search(query);
        } else if case_changed {
            self.refresh_search();
            self.search_index = self
                .search_index
                .min(self.search_hits.len().saturating_sub(1));
            if let Some((sheet, row, col)) = self.search_hits.get(self.search_index).copied() {
                self.focus_search_hit(sheet, row, col);
            }
        }
        if next {
            self.next_search_hit();
        } else if previous {
            self.prev_search_hit();
        }
        if replace_current || replace_all {
            let replace_result = if replace_all {
                self.workbook.replace_all_case(
                    &self.search_query,
                    &self.replace_with,
                    self.search_case_sensitive,
                )
            } else {
                let (row, col) = self.selected;
                self.workbook.replace_in_cell_case(
                    self.active_sheet,
                    row,
                    col,
                    &self.search_query,
                    &self.replace_with,
                    false,
                    self.search_case_sensitive,
                )
            };
            match replace_result {
                Ok(0) => self.replace_status = Some("未找到可替换的文本".to_owned()),
                Ok(count) => {
                    self.replace_status = Some(format!("已替换 {count} 处"));
                    self.refresh_search();
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if close {
            self.search_open = false;
        }
    }

    /// Common shortcuts: undo, redo, clear, copy and paste the selected cell.
    fn handle_shortcuts(&mut self, ui: &mut egui::Ui) {
        if ui.input(|input| input.modifiers.command && input.key_pressed(egui::Key::F)) {
            self.open_search();
        }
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
        let current_strike = formatting.strikethrough.unwrap_or(false);
        let current_align = formatting.horizontal_alignment;
        let mut bold = None;
        let mut italic = None;
        let mut strike = None;
        let mut fill = None;
        let mut text_color = None;
        let mut font_size = None;
        let mut align = None;
        let mut valign = None;
        let mut wrap = None;
        let mut merge: Option<bool> = None;
        let mut row_op: Option<RowOp> = None;
        let mut row_height: Option<Option<f64>> = None;
        let mut col_width: Option<Option<f64>> = None;
        let mut border: Option<BorderPreset> = None;
        let mut fill_direction: Option<FillDirection> = None;
        let mut autofit_columns = false;
        let mut sort_order: Option<SortOrder> = None;
        let mut toggle_hyperlink = false;
        let mut toggle_conditional = false;
        let current_auto_filter = self.workbook.auto_filter(self.active_sheet);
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
                                    ("文本", NumberFormatMutation::PlainText),
                                    ("数字", NumberFormatMutation::Number),
                                    ("百分比", NumberFormatMutation::Percent),
                                    ("科学", NumberFormatMutation::Scientific),
                                    ("货币", NumberFormatMutation::Currency),
                                    ("日期", NumberFormatMutation::Date),
                                    ("时间", NumberFormatMutation::Time),
                                    ("增加小数位", NumberFormatMutation::IncreaseDecimal),
                                    ("减少小数位", NumberFormatMutation::DecreaseDecimal),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        number_format = Some(format.clone());
                                    }
                                }
                            });
                        ui.label(
                            RichText::new(number_format_label(formatting.number_format))
                                .font(theme.small_font())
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
                        if ribbon_toggle(ui, Icon::Minus, "删除线", current_strike) {
                            strike = Some(!current_strike);
                        }
                        MenuButton::new("字号")
                            .icon(Icon::TextBox)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for size in [9.0, 10.0, 11.0, 14.0, 18.0, 24.0] {
                                    if menu_item(ui, &format!("{size:.0} pt"), None, None, false)
                                        .clicked()
                                    {
                                        font_size = Some(size);
                                    }
                                }
                            });
                        MenuButton::new("文字颜色")
                            .icon(Icon::Edit)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, color) in [
                                    ("主要文字", fill_hex(theme.palette.label_primary)),
                                    ("强调色", fill_hex(theme.palette.accent)),
                                    ("危险色", fill_hex(theme.palette.danger)),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        text_color = Some(color);
                                    }
                                }
                            });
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
                        MenuButton::new("垂直对齐").icon_only(true).show(ui, |ui| {
                            for (label, value) in [
                                ("顶端对齐", VerticalAlignment::Top),
                                ("垂直居中", VerticalAlignment::Middle),
                                ("底端对齐", VerticalAlignment::Bottom),
                            ] {
                                if menu_item(ui, label, None, None, false).clicked() {
                                    valign = Some(value);
                                }
                            }
                        });
                        MenuButton::new("文本换行").icon_only(true).show(ui, |ui| {
                            if menu_item(ui, "自动换行", None, None, false).clicked() {
                                wrap = Some(TextWrapping::Wrap);
                            }
                            if menu_item(ui, "溢出显示", None, None, false).clicked() {
                                wrap = Some(TextWrapping::Overflow);
                            }
                        });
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
                                ui.separator();
                                let filter_label = if current_auto_filter.is_some() {
                                    "取消自动筛选"
                                } else {
                                    "启用自动筛选"
                                };
                                if menu_item(ui, filter_label, None, None, false).clicked() {
                                    row_op = Some(if current_auto_filter.is_some() {
                                        RowOp::ClearFilter
                                    } else {
                                        RowOp::SetFilter
                                    });
                                }
                            });
                        MenuButton::new("行高")
                            .icon(Icon::List)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, value) in [
                                    ("行高 20", Some(20.0)),
                                    ("行高 30", Some(30.0)),
                                    ("行高 42", Some(42.0)),
                                    ("重置行高", None),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        row_height = Some(value);
                                    }
                                }
                            });
                        MenuButton::new("列宽")
                            .icon(Icon::Grid)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, value) in [
                                    ("列宽 10", Some(10.0)),
                                    ("列宽 16", Some(16.0)),
                                    ("列宽 24", Some(24.0)),
                                    ("重置列宽", None),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        col_width = Some(value);
                                    }
                                }
                                ui.separator();
                                if menu_item(ui, "自动调整列宽", None, None, false).clicked()
                                {
                                    autofit_columns = true;
                                }
                            });
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "编辑", |ui| {
                        if ribbon_action(ui, Icon::ExternalLink, "超链接", self.hyperlink_open) {
                            toggle_hyperlink = true;
                        }
                        if ribbon_action(ui, Icon::Alert, "条件格式", self.conditional_open) {
                            toggle_conditional = true;
                        }
                        if ribbon_action(ui, Icon::Copy, "复制单元格", true) {
                            let text = self.selected_text();
                            if !text.is_empty() {
                                ui.ctx().copy_text(text);
                            }
                        }
                        let can_down = bottom > top;
                        let can_right = right > left;
                        MenuButton::new("填充")
                            .icon(Icon::List)
                            .icon_only(true)
                            .show(ui, |ui| {
                                if menu_item(ui, "向下填充", None, None, !can_down).clicked()
                                    && can_down
                                {
                                    fill_direction = Some(FillDirection::Down);
                                }
                                if menu_item(ui, "向右填充", None, None, !can_right).clicked()
                                    && can_right
                                {
                                    fill_direction = Some(FillDirection::Right);
                                }
                            });
                        let can_sort = bottom > top;
                        MenuButton::new("排序")
                            .icon(Icon::List)
                            .icon_only(true)
                            .show(ui, |ui| {
                                if menu_item(ui, "升序排列", None, None, !can_sort).clicked()
                                    && can_sort
                                {
                                    sort_order = Some(SortOrder::Ascending);
                                }
                                if menu_item(ui, "降序排列", None, None, !can_sort).clicked()
                                    && can_sort
                                {
                                    sort_order = Some(SortOrder::Descending);
                                }
                            });
                    });
                });
            });

        if let Some(order) = sort_order {
            match self.sort_selection(order) {
                Ok(()) => self.error = None,
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if toggle_hyperlink {
            self.hyperlink_open = !self.hyperlink_open;
        }
        if toggle_conditional {
            self.conditional_open = !self.conditional_open;
        }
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
        if let Some(value) = strike {
            let patch = StylePatch {
                strikethrough: Some(value),
                ..Default::default()
            };
            if let Err(error) = self.workbook.patch_style(sheet, row, col, patch) {
                self.error = Some(error.to_string());
            }
        }
        if let Some(value) = font_size {
            let patch = StylePatch {
                font_size: Some(value),
                ..Default::default()
            };
            if let Err(error) = self.workbook.patch_style(sheet, row, col, patch) {
                self.error = Some(error.to_string());
            }
        }
        if let Some(color) = text_color {
            let patch = StylePatch {
                text_color: Some(color),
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
        if valign.is_some() || wrap.is_some() {
            let patch = StylePatch {
                vertical_alignment: valign,
                text_wrapping: wrap,
                ..Default::default()
            };
            if let Err(error) = self
                .workbook
                .patch_style_range(sheet, top, left, bottom, right, patch)
            {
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
                RowOp::SetFilter => self
                    .workbook
                    .set_auto_filter(sheet, Some((top, left, bottom, right))),
                RowOp::ClearFilter => self.workbook.set_auto_filter(sheet, None),
            };
            if let Err(error) = result {
                self.error = Some(error.to_string());
            }
        }
        if let Some(direction) = fill_direction {
            if let Err(error) = self
                .workbook
                .fill_selection(sheet, top, left, bottom, right, direction)
            {
                self.error = Some(error.to_string());
            }
        }
        if let Some(height) = row_height {
            for row in top..=bottom {
                if let Err(error) = self.workbook.set_row_height(sheet, row, height) {
                    self.error = Some(error.to_string());
                    break;
                }
            }
        }
        if let Some(width) = col_width {
            for col in left..=right {
                if let Err(error) = self.workbook.set_column_width(sheet, col, width) {
                    self.error = Some(error.to_string());
                    break;
                }
            }
        }
        if autofit_columns {
            if let Err(error) = self.workbook.autofit_columns(sheet, left, right) {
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
                            .font(theme.font_id(TextRole::MonoSmall))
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
        let mut open_url: Option<String> = None;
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
                if let Some((row, col)) = self.scroll_to.take() {
                    if let Some((x, y, w, h)) = self.workbook.cell_rect(sheet_index, row, col) {
                        let target =
                            egui::Rect::from_min_size(body + Vec2::new(x, y), Vec2::new(w, h));
                        ui.scroll_to_rect(target, Some(egui::Align::Center));
                    }
                }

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
                        let mut cell_style = sheet.cell_style(row, col);
                        let is_link = sheet.hyperlink_at(row, col).is_some();
                        if is_link && cell_style.text_color.is_none() {
                            cell_style.text_color = Some(theme.palette.accent);
                        }
                        let search_hit = !self.search_query.is_empty()
                            && self.search_hits.iter().any(|(sheet, hit_row, hit_col)| {
                                *sheet == sheet_index && *hit_row == row && *hit_col == col
                            });
                        let (fill, stroke) = if selected {
                            (theme.palette.accent_tint, theme.palette.border_hairline)
                        } else if search_hit {
                            (theme.palette.warning_surface, theme.palette.border_hairline)
                        } else if let Some(custom) = cell_style.fill {
                            (custom, theme.palette.border_hairline)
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
                            let wrap_width = cell_style
                                .wrap
                                .then_some((draw_rect.width() - 8.0).max(16.0));
                            let galley =
                                cell_galley(&painter, &text, &theme, cell_style, wrap_width);
                            let clip =
                                painter.with_clip_rect(draw_rect.shrink2(Vec2::new(3.0, 2.0)));
                            let x = match cell_style.align {
                                Some(HorizontalAlignment::Center) => {
                                    draw_rect.center().x - galley.size().x / 2.0
                                }
                                Some(HorizontalAlignment::Right) => {
                                    draw_rect.right() - 4.0 - galley.size().x
                                }
                                _ => draw_rect.left() + 4.0,
                            }
                            .max(draw_rect.left() + 4.0);
                            let y = match cell_style.valign {
                                Some(VerticalAlignment::Top) => draw_rect.top() + 3.0,
                                Some(VerticalAlignment::Bottom) => {
                                    draw_rect.bottom() - 3.0 - galley.size().y
                                }
                                _ => draw_rect.center().y - galley.size().y / 2.0,
                            };
                            let color = cell_style
                                .text_color
                                .unwrap_or(theme.palette.label_secondary);
                            let size = galley.size();
                            clip.galley(egui::Pos2::new(x, y), galley, color);
                            if is_link {
                                clip.line_segment(
                                    [
                                        egui::Pos2::new(x, y + size.y - 1.0),
                                        egui::Pos2::new(x + size.x, y + size.y - 1.0),
                                    ],
                                    Stroke::new(1.0, color),
                                );
                            }
                        }
                        if let Some((filter_top, filter_left, _, filter_right)) = sheet.auto_filter
                        {
                            if row == filter_top && col >= filter_left && col <= filter_right {
                                let cx = draw_rect.right() - 10.0;
                                let cy = draw_rect.center().y;
                                let triangle = vec![
                                    egui::Pos2::new(cx - 4.0, cy - 2.5),
                                    egui::Pos2::new(cx + 4.0, cy - 2.5),
                                    egui::Pos2::new(cx, cy + 3.0),
                                ];
                                painter.add(egui::Shape::convex_polygon(
                                    triangle,
                                    theme.palette.label_tertiary,
                                    Stroke::NONE,
                                ));
                            }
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
                            let open_link =
                                response.clicked() && ui.input(|input| input.modifiers.command);
                            if open_link {
                                if let Some(link) =
                                    self.workbook.hyperlink_at(sheet_index, row, col)
                                {
                                    if sheet_link_allowed(&link.target) {
                                        open_url = Some(link.target.clone());
                                    }
                                }
                            } else {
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

        if let Some(url) = open_url {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
        if let Some((row, col)) = clicked {
            self.selected = (row, col);
        }
        if clicked.is_some() {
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
    SetFilter,
    ClearFilter,
}

/// Worksheet tab actions offered by the sheet menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SheetAction {
    Add,
    Rename,
    Delete,
    MoveLeft,
    MoveRight,
    Names,
}

enum FormatAction {
    Copy,
    Paste,
    Clear,
    ClearFormatting,
}

fn quoted_sheet_name(name: &str) -> String {
    let simple = !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.');
    if simple {
        name.to_owned()
    } else {
        format!("'{}'", name.replace('\'', "''"))
    }
}

fn absolute_range_reference(
    sheet_name: &str,
    top: u32,
    left: u32,
    bottom: u32,
    right: u32,
) -> String {
    let start = ["$", &column_label(left), "$", &(top + 1).to_string()].concat();
    if (top, left) == (bottom, right) {
        format!("{}!{start}", quoted_sheet_name(sheet_name))
    } else {
        let end = ["$", &column_label(right), "$", &(bottom + 1).to_string()].concat();
        format!("{}!{start}:{end}", quoted_sheet_name(sheet_name))
    }
}

fn parse_hex_color(value: &str) -> Option<Color32> {
    let hex = value.trim().trim_start_matches('#');
    let hex = if hex.len() == 8 { &hex[2..] } else { hex };
    if hex.len() != 6 {
        return None;
    }
    let byte = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).ok();
    Some(Color32::from_rgb(byte(0..2)?, byte(2..4)?, byte(4..6)?))
}

fn cell_visual_style(formatting: &betteroffice_xlsx::SelectionFormatting) -> CellVisualStyle {
    CellVisualStyle {
        bold: formatting.bold.unwrap_or(false),
        italic: formatting.italic.unwrap_or(false),
        strikethrough: formatting.strikethrough.unwrap_or(false),
        font_size: formatting.font_size.map(|size| (size * 96.0 / 72.0) as f32),
        text_color: formatting.text_color.as_deref().and_then(parse_hex_color),
        fill: formatting.fill_color.as_deref().and_then(parse_hex_color),
        align: formatting.horizontal_alignment,
        valign: formatting.vertical_alignment,
        wrap: formatting.text_wrapping == Some(TextWrapping::Wrap),
    }
}

fn cell_galley(
    painter: &egui::Painter,
    text: &str,
    theme: &Theme,
    style: CellVisualStyle,
    wrap_width: Option<f32>,
) -> std::sync::Arc<egui::Galley> {
    let color = style.text_color.unwrap_or(theme.palette.label_secondary);
    let mut font = theme.font_id(TextRole::Caption);
    if let Some(size) = style.font_size {
        font.size = size.clamp(8.0, 28.0);
    }
    if style.bold {
        font = theme.heading_font(font.size);
    }
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width.unwrap_or(f32::INFINITY);
    job.wrap.break_anywhere = wrap_width.is_some();
    job.append(
        &truncate(text, 60),
        0.0,
        TextFormat {
            font_id: font,
            color,
            italics: style.italic,
            strikethrough: if style.strikethrough {
                Stroke::new(1.0, color)
            } else {
                Stroke::NONE
            },
            ..Default::default()
        },
    );
    painter.layout_job(job)
}

/// A palette colour as the `#rrggbb` an engine fill takes.
fn conditional_hex(color: Option<&str>) -> Result<Option<String>, SheetError> {
    let Some(color) = color else {
        return Ok(None);
    };
    let value = color.trim().trim_start_matches('#');
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(SheetError("条件格式颜色需为 #RRGGBB 格式".to_owned()));
    }
    Ok(Some(format!("#{}", value.to_ascii_uppercase())))
}

fn color_label(index: u8) -> &'static str {
    match index {
        0 => "绿色",
        1 => "红色",
        2 => "黄色",
        _ => "蓝色",
    }
}

fn sheet_link_allowed(url: &str) -> bool {
    let url = url.trim();
    !url.chars().any(char::is_whitespace)
        && (url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:"))
}

fn fill_hex(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

fn replace_text(
    text: &str,
    query: &str,
    replacement: &str,
    all: bool,
    case_sensitive: bool,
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
                if case_sensitive {
                    haystack[index + offset] == needle[offset]
                } else {
                    haystack[index + offset]
                        .to_lowercase()
                        .eq(needle[offset].to_lowercase())
                }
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
    fn wraps_and_vertically_aligns_cells() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .patch_style_range(
                0,
                0,
                0,
                0,
                0,
                StylePatch {
                    text_wrapping: Some(TextWrapping::Wrap),
                    vertical_alignment: Some(VerticalAlignment::Bottom),
                    ..Default::default()
                },
            )
            .expect("patch wrap/valign");
        let formatting = workbook.formatting(0, 0, 0, 0, 0).expect("formatting");
        assert_eq!(formatting.text_wrapping, Some(TextWrapping::Wrap));
        assert_eq!(
            formatting.vertical_alignment,
            Some(VerticalAlignment::Bottom)
        );
        let style = workbook.sheet(0).expect("sheet").cell_style(0, 0);
        assert!(style.wrap);
        assert_eq!(style.valign, Some(VerticalAlignment::Bottom));
    }

    #[test]
    fn sets_row_height_and_column_width() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        let (_, _, _, before_height) = workbook.cell_rect(0, 1, 0).expect("B1 rect");
        workbook
            .set_row_height(0, 1, Some(36.0))
            .expect("row height");
        let (_, _, _, after_height) = workbook.cell_rect(0, 1, 0).expect("B1 rect");
        assert!(after_height > before_height);
        workbook
            .set_row_height(0, 1, None)
            .expect("reset row height");
        let (_, _, before_width, _) = workbook.cell_rect(0, 1, 1).expect("B2 rect");
        workbook
            .set_column_width(0, 1, Some(20.0))
            .expect("column width");
        let (_, _, after_width, _) = workbook.cell_rect(0, 1, 1).expect("B2 rect");
        assert!(after_width > before_width);
        workbook
            .set_column_width(0, 1, None)
            .expect("reset column width");
        assert!(workbook.set_row_height(0, 1, Some(-1.0)).is_err());
        assert!(workbook.set_column_width(0, 1, Some(300.0)).is_err());
    }

    #[test]
    fn autofits_columns_to_their_displayed_text() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .edit_cell(0, 3, 5, "这是一段很长的测试文本")
            .expect("long text");
        let (_, _, before_width, _) = workbook.cell_rect(0, 3, 5).expect("cell rect");
        workbook.autofit_columns(0, 5, 5).expect("autofit");
        let (_, _, after_width, _) = workbook.cell_rect(0, 3, 5).expect("cell rect");
        assert!(after_width > before_width);
        assert!(workbook.autofit_columns(0, 2, 1).is_err());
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
        workbook
            .patch_style(
                0,
                2,
                0,
                StylePatch {
                    bold: Some(true),
                    italic: Some(true),
                    font_size: Some(16.0),
                    text_color: Some("#ff0000".to_owned()),
                    fill_color: Some("#00ff00".to_owned()),
                    horizontal_alignment: Some(HorizontalAlignment::Center),
                    ..Default::default()
                },
            )
            .expect("styled cell");
        let style = workbook.sheet(0).expect("sheet").cell_style(2, 0);
        assert!(style.bold);
        assert!(style.italic);
        assert_eq!(style.font_size, Some(16.0_f32 * 96.0 / 72.0));
        assert_eq!(style.text_color, Some(Color32::from_rgb(255, 0, 0)));
        assert_eq!(style.fill, Some(Color32::from_rgb(0, 255, 0)));
        assert_eq!(style.align, Some(HorizontalAlignment::Center));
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
    fn copies_and_applies_cell_formatting() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .edit_cells(
                0,
                &[
                    (20, 0, "源".to_owned()),
                    (20, 1, "目标".to_owned()),
                    (21, 1, "目标 2".to_owned()),
                ],
            )
            .expect("seed");
        workbook
            .patch_style(
                0,
                20,
                0,
                StylePatch {
                    bold: Some(true),
                    italic: Some(true),
                    font_size: Some(16.0),
                    fill_color: Some("#ffeeaa".to_owned()),
                    text_color: Some("#112233".to_owned()),
                    horizontal_alignment: Some(HorizontalAlignment::Center),
                    vertical_alignment: Some(VerticalAlignment::Middle),
                    ..Default::default()
                },
            )
            .expect("style source");
        assert!(!workbook.has_copied_format());
        assert!(workbook.apply_copied_format(0, 20, 1, 21, 1).is_err());
        workbook.copy_format(0, 20, 0, 20, 0).expect("copy format");
        assert!(workbook.has_copied_format());
        workbook
            .apply_copied_format(0, 20, 1, 21, 1)
            .expect("apply format");
        let source = workbook.sheet(0).expect("sheet").cell_style(20, 0);
        let target = workbook.sheet(0).expect("sheet").cell_style(21, 1);
        assert!(target.bold && target.italic);
        assert_eq!(target.font_size, source.font_size);
        assert_eq!(target.text_color, source.text_color);
        assert_eq!(target.fill, source.fill);
        assert_eq!(target.align, source.align);
        assert_eq!(target.valign, source.valign);
        let reopened = Workbook::from_bytes(workbook.save_bytes().expect("save"))
            .expect("reopen formatted workbook");
        let style = reopened.sheet(0).expect("sheet").cell_style(20, 1);
        assert!(style.bold && style.italic);
        assert_eq!(style.fill, source.fill);
        workbook.clear_copied_format();
        assert!(!workbook.has_copied_format());
        assert!(workbook.apply_copied_format(0, 20, 1, 21, 1).is_err());
    }

    #[test]
    fn clears_cell_formatting_and_number_formats() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        let baseline = workbook.sheet(0).expect("sheet").cell_style(1, 0);
        workbook.edit_cell(0, 20, 0, "42").expect("seed value");
        workbook
            .patch_style(
                0,
                20,
                0,
                StylePatch {
                    bold: Some(true),
                    italic: Some(true),
                    font_size: Some(18.0),
                    fill_color: Some("#ffeeaa".to_owned()),
                    text_color: Some("#112233".to_owned()),
                    horizontal_alignment: Some(HorizontalAlignment::Center),
                    ..Default::default()
                },
            )
            .expect("style cell");
        workbook
            .set_number_format(0, 20, 0, NumberFormatMutation::Percent)
            .expect("percent format");
        let style = workbook.sheet(0).expect("sheet").cell_style(20, 0);
        assert!(style.bold && style.italic && style.fill.is_some());
        workbook
            .clear_formatting(0, 20, 0, 20, 0)
            .expect("clear formatting");
        let sheet = workbook.sheet(0).expect("sheet");
        let cleared = sheet.cell_style(20, 0);
        assert!(!cleared.bold && !cleared.italic);
        assert_eq!(cleared.font_size, baseline.font_size);
        assert_eq!(cleared.text_color, baseline.text_color);
        assert_eq!(cleared.fill, baseline.fill);
        assert_eq!(cleared.align, baseline.align);
        assert_eq!(cleared.valign, baseline.valign);
        assert_eq!(sheet.cell_text(20, 0), "42");
        let formatting = workbook.formatting(0, 20, 0, 20, 0).expect("formatting");
        assert!(matches!(
            formatting.number_format,
            None | Some(betteroffice_xlsx::NumberFormatKind::Automatic)
        ));
        workbook.undo().expect("undo clear");
        assert!(workbook.sheet(0).expect("sheet").cell_style(20, 0).bold);
        workbook
            .clear_formatting(0, 20, 0, 20, 0)
            .expect("clear again");
        let reopened =
            Workbook::from_bytes(workbook.save_bytes().expect("save")).expect("reopen cleared");
        assert!(!reopened.sheet(0).expect("sheet").cell_style(20, 0).bold);
        assert_eq!(reopened.sheet(0).expect("sheet").cell_text(20, 0), "42");
    }

    #[test]
    fn sorts_rows_by_key_preserving_styles_and_translating_formulas() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .edit_cells(
                0,
                &[
                    (30, 0, "c".to_owned()),
                    (30, 1, "3".to_owned()),
                    (30, 2, "=B31*10".to_owned()),
                    (31, 0, "a".to_owned()),
                    (31, 1, "1".to_owned()),
                    (31, 2, "=B32*10".to_owned()),
                    (32, 0, "b".to_owned()),
                    (32, 1, "2".to_owned()),
                    (32, 2, "=B33*10".to_owned()),
                ],
            )
            .expect("seed");
        workbook
            .patch_style(
                0,
                30,
                0,
                StylePatch {
                    bold: Some(true),
                    ..Default::default()
                },
            )
            .expect("style c row");
        workbook
            .sort_range(0, 30, 0, 32, 2, 1, SortOrder::Ascending)
            .expect("sort ascending");
        let sheet = workbook.sheet(0).expect("sheet");
        assert_eq!(sheet.cell_text(30, 0), "a");
        assert_eq!(sheet.cell_text(31, 0), "b");
        assert_eq!(sheet.cell_text(32, 0), "c");
        assert_eq!(sheet.cell_text(30, 2), "10");
        assert_eq!(sheet.cell_text(31, 2), "20");
        assert_eq!(sheet.cell_text(32, 2), "30");
        assert_eq!(
            workbook.cell_input(0, 30, 2),
            "=B31*10",
            "moved formulas translate their relative row references"
        );
        assert!(sheet.cell_style(32, 0).bold);
        assert!(!sheet.cell_style(30, 0).bold);
        workbook
            .sort_range(0, 30, 0, 32, 2, 1, SortOrder::Descending)
            .expect("sort descending");
        let sheet = workbook.sheet(0).expect("sheet");
        assert_eq!(sheet.cell_text(30, 0), "c");
        assert_eq!(sheet.cell_text(31, 0), "b");
        assert_eq!(sheet.cell_text(32, 0), "a");
        assert_eq!(sheet.cell_text(30, 2), "30");
        assert!(sheet.cell_style(30, 0).bold);
        workbook.undo().expect("undo");
        let sheet = workbook.sheet(0).expect("sheet");
        assert_eq!(sheet.cell_text(30, 0), "a");
        assert_eq!(sheet.cell_text(32, 0), "c");
    }

    #[test]
    fn sort_keeps_blanks_last_and_rejects_unsafe_ranges() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .edit_cells(
                0,
                &[
                    (40, 0, "b".to_owned()),
                    (41, 0, String::new()),
                    (42, 0, "a".to_owned()),
                ],
            )
            .expect("seed");
        workbook
            .sort_range(0, 40, 0, 42, 0, 0, SortOrder::Ascending)
            .expect("ascending");
        let sheet = workbook.sheet(0).expect("sheet");
        assert_eq!(sheet.cell_text(40, 0), "a");
        assert_eq!(sheet.cell_text(41, 0), "b");
        assert_eq!(sheet.cell_text(42, 0), "");
        workbook
            .sort_range(0, 40, 0, 42, 0, 0, SortOrder::Descending)
            .expect("descending");
        let sheet = workbook.sheet(0).expect("sheet");
        assert_eq!(sheet.cell_text(40, 0), "b");
        assert_eq!(sheet.cell_text(41, 0), "a");
        assert_eq!(sheet.cell_text(42, 0), "");
        assert!(workbook
            .sort_range(0, 40, 0, 40, 0, 0, SortOrder::Ascending)
            .is_err());
        assert!(workbook
            .sort_range(0, 40, 0, 42, 0, 1, SortOrder::Ascending)
            .is_err());
        workbook.merge_cells(0, 50, 0, 51, 0).expect("merge");
        assert!(workbook
            .sort_range(0, 50, 0, 51, 0, 0, SortOrder::Ascending)
            .is_err());
    }

    #[test]
    fn sort_selection_uses_active_column() {
        let mut view = SheetView::from_bytes(SAMPLE.to_vec()).expect("view");
        view.workbook
            .edit_cells(
                0,
                &[
                    (60, 0, "b".to_owned()),
                    (60, 1, "2".to_owned()),
                    (61, 0, "a".to_owned()),
                    (61, 1, "1".to_owned()),
                ],
            )
            .expect("seed");
        view.select_range(60, 0, 61, 1);
        view.sort_selection(SortOrder::Ascending).expect("sort");
        assert_eq!(view.selected_cell(), (61, 1));
        let sheet = view.workbook.sheet(0).expect("sheet");
        assert_eq!(sheet.cell_text(60, 0), "a");
        assert_eq!(sheet.cell_text(61, 0), "b");
    }

    #[test]
    fn defines_names_and_uses_them_in_formulas() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .edit_cells(
                0,
                &[
                    (0, 0, "2".to_owned()),
                    (1, 0, "3".to_owned()),
                    (2, 0, "=SUM(Sales)".to_owned()),
                ],
            )
            .expect("seed cells");
        workbook
            .define_range_name(0, 0, 0, 1, 0, "Sales")
            .expect("define range");
        let sheet_name = workbook.sheet(0).expect("sheet").name.clone();
        let names = workbook.defined_names();
        let sales = names
            .iter()
            .find(|name| name.name == "Sales")
            .expect("Sales name");
        assert!(sales.refers_to.ends_with("!$A$1:$A$2"));
        assert!(sales.refers_to.contains(&sheet_name));
        assert_eq!(sales.sheet, None);
        assert_eq!(workbook.sheet(0).expect("sheet").cell_text(2, 0), "5");
        let quoted = format!("'{}'!$A$1", sheet_name.replace('\'', "''"));
        workbook
            .define_name("LocalRate", &quoted, Some(0))
            .expect("local name");
        let names = workbook.defined_names();
        assert!(names
            .iter()
            .any(|name| name.name == "LocalRate" && name.sheet == Some(0)));
        assert!(workbook.define_name("", "$A$1", None).is_err());
        assert!(workbook.define_name("Bad Name", "$A$1", None).is_err());
        assert!(workbook.define_name("A1", "$A$1", None).is_err());
        assert!(workbook.define_name("Sales2", "", None).is_err());
        let reopened =
            Workbook::from_bytes(workbook.save_bytes().expect("save")).expect("reopen names");
        let names = reopened.defined_names();
        assert!(names.iter().any(|name| name.name == "Sales"));
        assert_eq!(reopened.sheet(0).expect("sheet").cell_text(2, 0), "5");
        workbook
            .delete_name("LocalRate", Some(0))
            .expect("delete local name");
        assert!(!workbook
            .defined_names()
            .iter()
            .any(|name| name.name == "LocalRate"));
        workbook
            .delete_name("Missing", None)
            .expect("missing is no-op");
        let new_sheet = workbook.add_sheet(Some("Sales Data")).expect("new sheet");
        assert!(workbook
            .define_range_name(new_sheet, 0, 0, 0, 1, "Header Pair")
            .is_err());
        workbook
            .define_range_name(new_sheet, 0, 0, 0, 1, "HeaderPair")
            .expect("define on quoted sheet");
        assert!(workbook
            .defined_names()
            .iter()
            .any(|name| name.name == "HeaderPair" && name.refers_to == "'Sales Data'!$A$1:$B$1"));
    }

    #[test]
    fn sets_and_clears_auto_filter() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        assert_eq!(workbook.auto_filter(0), None);
        workbook
            .set_auto_filter(0, Some((0, 0, 5, 3)))
            .expect("set filter");
        assert_eq!(workbook.auto_filter(0), Some((0, 0, 5, 3)));
        assert_eq!(
            workbook.sheet(0).expect("sheet").auto_filter,
            Some((0, 0, 5, 3))
        );
        let reopened =
            Workbook::from_bytes(workbook.save_bytes().expect("save")).expect("reopen filter");
        assert_eq!(reopened.auto_filter(0), Some((0, 0, 5, 3)));
        workbook.set_auto_filter(0, None).expect("clear filter");
        assert_eq!(workbook.auto_filter(0), None);
        assert!(workbook.set_auto_filter(0, Some((3, 0, 1, 0))).is_err());
        workbook.undo().expect("undo clear filter");
        assert_eq!(workbook.auto_filter(0), Some((0, 0, 5, 3)));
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
    fn fills_down_and_right_with_relative_formulas() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .edit_cells(
                0,
                &[
                    (9, 0, "3".to_owned()),
                    (10, 0, "4".to_owned()),
                    (11, 0, "5".to_owned()),
                    (12, 0, "6".to_owned()),
                    (9, 1, "=A10*2".to_owned()),
                ],
            )
            .expect("seed cells");
        workbook
            .fill_selection(0, 9, 1, 12, 1, FillDirection::Down)
            .expect("fill down");
        let sheet = workbook.sheet(0).expect("sheet");
        assert_eq!(sheet.cell_text(9, 1), "6");
        assert_eq!(sheet.cell_text(10, 1), "8");
        assert_eq!(sheet.cell_text(11, 1), "10");
        assert_eq!(sheet.cell_text(12, 1), "12");
        assert!(sheet.cell(12, 1).formula().is_some());
        workbook
            .edit_cells(0, &[(8, 0, "2".to_owned()), (8, 1, "=A9*10".to_owned())])
            .expect("seed horizontal formula");
        workbook
            .fill_selection(0, 8, 1, 8, 2, FillDirection::Right)
            .expect("fill right");
        let sheet = workbook.sheet(0).expect("sheet");
        assert_eq!(sheet.cell_text(8, 1), "20");
        assert_eq!(sheet.cell_text(8, 2), "200");
        assert!(workbook
            .fill_selection(0, 9, 0, 9, 0, FillDirection::Down)
            .is_err());
        assert!(workbook
            .fill_selection(0, 9, 0, 9, 0, FillDirection::Right)
            .is_err());
    }

    #[test]
    fn searches_cells_and_navigates_matches() {
        let mut view = SheetView::from_bytes(SAMPLE.to_vec()).expect("view");
        view.set_search("claude");
        assert!(view.search_hits() >= 1);
        assert_eq!(view.active_sheet(), 0);
        assert_eq!(view.selected_cell(), (2, 0));
        view.set_search("e");
        let total = view.search_hits();
        assert!(total > 1, "sample workbook should have several 'e' cells");
        view.next_search_hit();
        assert_eq!(view.search_index(), 1);
        view.prev_search_hit();
        assert_eq!(view.search_index(), 0);
        view.set_search("no-such-cell-xyz");
        assert_eq!(view.search_hits(), 0);
        assert_eq!(view.selected_cell(), (2, 0));
    }

    #[test]
    fn replaces_text_cells_and_skips_formulas() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .edit_cells(
                0,
                &[
                    (10, 0, "Hello hello".to_owned()),
                    (10, 1, "HELLO".to_owned()),
                    (10, 2, "=\"hello\"".to_owned()),
                ],
            )
            .expect("seed cells");
        assert_eq!(
            workbook
                .replace_in_cell(0, 10, 0, "hello", "HI", false)
                .expect("replace first"),
            1
        );
        assert_eq!(
            workbook.sheet(0).expect("sheet").cell_text(10, 0),
            "HI hello"
        );
        assert_eq!(
            workbook
                .replace_in_cell(0, 10, 0, "hello", "HI", true)
                .expect("replace rest"),
            1
        );
        assert_eq!(workbook.sheet(0).expect("sheet").cell_text(10, 0), "HI HI");
        assert_eq!(workbook.replace_all("hello", "ok").expect("replace all"), 1);
        assert_eq!(workbook.sheet(0).expect("sheet").cell_text(10, 1), "ok");
        assert_eq!(workbook.cell_input(0, 10, 2), "=\"hello\"");
        assert_eq!(workbook.replace_all("missing", "x").expect("no matches"), 0);
        assert!(workbook.replace_all("  ", "x").is_err());
    }

    #[test]
    fn searches_and_replaces_case_sensitively() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .edit_cells(
                0,
                &[
                    (30, 0, "CaseProbe".to_owned()),
                    (31, 0, "caseprobe".to_owned()),
                ],
            )
            .expect("seed cells");
        assert_eq!(workbook.search_text("caseprobe").len(), 2);
        assert_eq!(workbook.search_text_case("caseprobe", true).len(), 1);
        assert_eq!(workbook.search_text_case("CaseProbe", true).len(), 1);
        assert_eq!(
            workbook
                .replace_in_cell_case(0, 30, 0, "caseprobe", "X", false, true)
                .expect("no case match"),
            0
        );
        assert_eq!(
            workbook
                .replace_in_cell_case(0, 31, 0, "caseprobe", "X", true, true)
                .expect("case match"),
            1
        );
        let sheet = workbook.sheet(0).expect("sheet");
        assert_eq!(sheet.cell_text(30, 0), "CaseProbe");
        assert_eq!(sheet.cell_text(31, 0), "X");
        assert_eq!(
            workbook
                .replace_all_case("CASEPROBE", "Y", true)
                .expect("no exact match"),
            0
        );
        assert_eq!(
            workbook
                .replace_all_case("CASEPROBE", "Y", false)
                .expect("case-insensitive match"),
            1
        );
        assert_eq!(workbook.sheet(0).expect("sheet").cell_text(30, 0), "Y");
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook
            .edit_cells(
                0,
                &[
                    (30, 0, "CaseProbe".to_owned()),
                    (31, 0, "caseprobe".to_owned()),
                ],
            )
            .expect("seed cells");
        let mut view = SheetView::new(workbook);
        view.set_search("caseprobe");
        assert_eq!(view.search_hits(), 2);
        view.set_search_case_sensitive(true);
        assert_eq!(view.search_hits(), 1);
        assert_eq!(view.selected_cell(), (31, 0));
        assert!(view.search_case_sensitive());
        view.set_search_case_sensitive(false);
        assert_eq!(view.search_hits(), 2);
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

    #[test]
    fn conditional_formats_highlight_and_persist() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        workbook.edit_cell(0, 20, 0, "5").expect("positive");
        workbook.edit_cell(0, 21, 0, "-2").expect("negative");
        let base_fill = workbook.sheet(0).expect("sheet").cell_style(20, 0).fill;
        assert!(workbook
            .add_conditional_format(
                0,
                20,
                0,
                21,
                0,
                ConditionalOperator::GreaterThan,
                &["0", "1"],
                Some("#ccffcc"),
                Some("#006600"),
                true,
            )
            .is_err());
        assert!(workbook
            .add_conditional_format(
                0,
                20,
                0,
                21,
                0,
                ConditionalOperator::Between,
                &["0"],
                Some("#ccffcc"),
                None,
                false,
            )
            .is_err());
        workbook
            .add_conditional_format(
                0,
                20,
                0,
                21,
                0,
                ConditionalOperator::GreaterThan,
                &["0"],
                Some("#ccffcc"),
                Some("#006600"),
                true,
            )
            .expect("positive rule");
        workbook
            .add_conditional_format(
                0,
                20,
                0,
                21,
                0,
                ConditionalOperator::LessThan,
                &["0"],
                Some("#ffcccc"),
                Some("#990000"),
                false,
            )
            .expect("negative rule");
        assert_eq!(workbook.conditional_formats(0).len(), 2);
        let positive = workbook.sheet(0).expect("sheet").cell_style(20, 0);
        assert_eq!(positive.fill, Some(Color32::from_rgb(0xcc, 0xff, 0xcc)));
        assert_eq!(positive.text_color, Some(Color32::from_rgb(0, 0x66, 0)));
        assert!(positive.bold);
        let negative = workbook.sheet(0).expect("sheet").cell_style(21, 0);
        assert_eq!(negative.fill, Some(Color32::from_rgb(0xff, 0xcc, 0xcc)));
        assert!(!negative.bold);
        let mut reopened =
            Workbook::from_bytes(workbook.save_bytes().expect("save")).expect("reopen");
        assert_eq!(reopened.conditional_formats(0).len(), 2);
        assert_eq!(
            reopened.sheet(0).expect("sheet").cell_style(20, 0).fill,
            Some(Color32::from_rgb(0xcc, 0xff, 0xcc))
        );
        let first_id = reopened.conditional_formats(0)[0].id.clone();
        reopened
            .remove_conditional_format(0, &first_id)
            .expect("remove one rule");
        assert_eq!(reopened.conditional_formats(0).len(), 1);
        assert!(reopened
            .conditional_formats(0)
            .iter()
            .all(|rule| rule.operator == "lessThan"));
        assert_eq!(
            reopened.sheet(0).expect("sheet").cell_style(20, 0).fill,
            base_fill
        );
        assert_eq!(
            reopened.sheet(0).expect("sheet").cell_style(21, 0).fill,
            Some(Color32::from_rgb(0xff, 0xcc, 0xcc))
        );
        assert!(reopened.remove_conditional_format(0, "missing").is_err());
        reopened.clear_conditional_formats(0).expect("clear rules");
        assert!(reopened.conditional_formats(0).is_empty());
        assert_eq!(
            reopened.sheet(0).expect("sheet").cell_style(20, 0).fill,
            base_fill
        );
    }

    #[test]
    fn hyperlinks_round_trip_and_validate() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        assert!(workbook
            .set_hyperlink(0, 0, 0, 0, 0, "javascript:alert(1)")
            .is_err());
        workbook
            .set_hyperlink(0, 0, 0, 0, 0, "https://example.com/docs")
            .expect("set link");
        assert_eq!(
            workbook
                .hyperlink_at(0, 0, 0)
                .map(|link| link.target.as_str()),
            Some("https://example.com/docs")
        );
        let reopened = Workbook::from_bytes(workbook.save_bytes().expect("save")).expect("reopen");
        assert_eq!(
            reopened
                .hyperlink_at(0, 0, 0)
                .map(|link| link.target.as_str()),
            Some("https://example.com/docs")
        );
        let mut reopened = reopened;
        reopened
            .remove_hyperlink(0, 0, 0, 0, 0)
            .expect("remove link");
        assert!(reopened.hyperlink_at(0, 0, 0).is_none());
    }

    #[test]
    fn adds_renames_moves_and_deletes_sheets() {
        let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("parse xlsx");
        let original = workbook.sheet_count();
        let added = workbook.add_sheet(None).expect("add sheet");
        assert_eq!(added, original);
        assert_eq!(workbook.sheet_count(), original + 1);
        workbook.rename_sheet(added, "汇总").expect("rename sheet");
        assert_eq!(workbook.sheet(added).expect("sheet").name, "汇总");
        assert!(workbook.rename_sheet(added, "汇总").is_ok());
        assert!(workbook.rename_sheet(added, "  ").is_err());
        assert!(workbook.add_sheet(Some("汇总")).is_err());
        workbook.move_sheet(added, 0).expect("move sheet");
        assert_eq!(workbook.sheet(0).expect("sheet").name, "汇总");
        workbook.delete_sheet(0).expect("delete sheet");
        assert_eq!(workbook.sheet_count(), original);
        while workbook.sheet_count() > 1 {
            workbook.delete_sheet(0).expect("delete extra sheet");
        }
        assert!(workbook.delete_sheet(0).is_err());
    }
}
