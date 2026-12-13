//! New workbooks from rows. BetterOffice 0.6 exposes no public creation path
//! for Word or Slides documents; those stay open-and-edit.

use betteroffice_xlsx::{
    Cell as EngineCell, CellRef as EngineCellRef, CellValue as EngineCellValue,
    Sheet as EngineSheet, Workbook as EngineWorkbook, WorkbookModel, MAX_COLS, MAX_ROWS,
};

use crate::{OfficeError, Workbook};

/// An empty workbook with one named sheet.
pub fn new_workbook(sheet_name: &str) -> Result<Workbook, OfficeError> {
    tables_to_workbook(&[(sheet_name, &[])])
}

/// A single-sheet workbook from rows of entered text.
pub fn rows_to_workbook(sheet_name: &str, rows: &[Vec<String>]) -> Result<Workbook, OfficeError> {
    tables_to_workbook(&[(sheet_name, rows)])
}

/// A multi-sheet workbook; each table becomes one sheet in order.
pub fn tables_to_workbook(tables: &[(&str, &[Vec<String>])]) -> Result<Workbook, OfficeError> {
    if tables.is_empty() {
        return Err(OfficeError::invalid_request("至少需要一个工作表"));
    }
    let mut model = WorkbookModel::default();
    for (name, rows) in tables {
        let mut sheet = EngineSheet::new(*name);
        for (row, record) in rows.iter().enumerate() {
            for (col, input) in record.iter().enumerate() {
                let (row, col) = (row as u32, col as u32);
                if row >= MAX_ROWS || col >= MAX_COLS {
                    return Err(OfficeError::invalid_request("行列超出工作表上限"));
                }
                let (value, formula) = parse_input(input);
                sheet.set_cell(
                    EngineCellRef::new(row, col),
                    EngineCell {
                        value,
                        formula,
                        style: None,
                    },
                );
            }
        }
        model.sheets.push(sheet);
    }
    let engine = EngineWorkbook::from_model(model)
        .map_err(|error| OfficeError::Engine(error.to_string()))?;
    let bytes = engine
        .save()
        .map_err(|error| OfficeError::Engine(error.to_string()))?;
    Workbook::from_bytes(bytes).map_err(|error| OfficeError::Engine(error.0))
}

/// Numbers and booleans become typed cells; `=…` becomes a formula the engine
/// recalculates on open. Leading zeros keep text so codes like `007` survive.
fn parse_input(input: &str) -> (EngineCellValue, Option<String>) {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return (EngineCellValue::Empty, None);
    }
    if let Some(formula) = trimmed.strip_prefix('=') {
        return (EngineCellValue::Empty, Some(formula.to_owned()));
    }
    if trimmed.eq_ignore_ascii_case("true") {
        return (EngineCellValue::Bool { value: true }, None);
    }
    if trimmed.eq_ignore_ascii_case("false") {
        return (EngineCellValue::Bool { value: false }, None);
    }
    let numeric = !(trimmed.len() > 1 && trimmed.starts_with('0') && !trimmed.starts_with("0."))
        && !trimmed.starts_with('+');
    if numeric {
        if let Ok(value) = trimmed.parse::<f64>() {
            if value.is_finite() {
                return (EngineCellValue::Number { value }, None);
            }
        }
    }
    (
        EngineCellValue::Text {
            value: input.to_owned(),
        },
        None,
    )
}
