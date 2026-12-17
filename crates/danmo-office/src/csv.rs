//! CSV understanding: read tables, export sheets, import tables as workbooks.

use std::path::Path;

use crate::{OfficeError, Workbook};

/// A parsed CSV table. `headers` is present when the first row was read as
/// one; `rows` never includes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CsvTable {
    pub headers: Option<Vec<String>>,
    pub rows: Vec<Vec<String>>,
}

/// Parse CSV bytes (RFC 4180 quoting, CRLF tolerated, ragged rows allowed).
pub fn read_csv(bytes: &[u8], has_headers: bool) -> Result<CsvTable, OfficeError> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(has_headers)
        .flexible(true)
        .from_reader(bytes);
    let headers = if has_headers {
        Some(
            reader
                .headers()
                .map_err(|error| OfficeError::invalid_request(format!("CSV 表头无效：{error}")))?
                .iter()
                .map(str::to_owned)
                .collect(),
        )
    } else {
        None
    };
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record
            .map_err(|error| OfficeError::invalid_request(format!("CSV 记录无效：{error}")))?;
        rows.push(record.iter().map(str::to_owned).collect());
    }
    Ok(CsvTable { headers, rows })
}

pub fn read_csv_path(path: impl AsRef<Path>, has_headers: bool) -> Result<CsvTable, OfficeError> {
    let path = path.as_ref();
    let bytes = std::fs::read(path)
        .map_err(|error| OfficeError::Io(format!("无法读取 {}：{error}", path.display())))?;
    read_csv(&bytes, has_headers)
}

/// Serialize a table back to CSV bytes with proper quoting.
pub fn write_csv(table: &CsvTable) -> Result<Vec<u8>, OfficeError> {
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    if let Some(headers) = &table.headers {
        writer
            .write_record(headers)
            .map_err(|error| OfficeError::Io(error.to_string()))?;
    }
    for row in &table.rows {
        writer
            .write_record(row)
            .map_err(|error| OfficeError::Io(error.to_string()))?;
    }
    writer
        .into_inner()
        .map_err(|error| OfficeError::Io(error.to_string()))
}

/// Export one sheet's used rectangle as CSV, using the engine's displayed
/// text (formulas resolved, number formats applied). Sheets larger than 2
/// million cells are refused; export a rectangle with [`sheet_range_to_csv`].
pub fn sheet_to_csv(workbook: &Workbook, sheet: usize) -> Result<String, OfficeError> {
    let target = workbook
        .sheet(sheet)
        .ok_or_else(|| OfficeError::invalid_request(format!("工作表不存在：{sheet}")))?;
    let (rows, cols) = (target.max_row, target.max_col);
    if rows == 0 || cols == 0 {
        return Ok(String::new());
    }
    sheet_range_to_csv(workbook, sheet, (0, 0, rows - 1, cols - 1))
}

/// Export an inclusive rectangle `(top, left, bottom, right)` as CSV. The
/// understanding path for wide or huge sheets: read a window, not the grid.
pub fn sheet_range_to_csv(
    workbook: &Workbook,
    sheet: usize,
    (top, left, bottom, right): crate::CellRect,
) -> Result<String, OfficeError> {
    let target = workbook
        .sheet(sheet)
        .ok_or_else(|| OfficeError::invalid_request(format!("工作表不存在：{sheet}")))?;
    if bottom < top || right < left {
        return Err(OfficeError::invalid_request("区域上下界颠倒"));
    }
    if u64::from(bottom - top + 1) * u64::from(right - left + 1) > 2_000_000 {
        return Err(OfficeError::invalid_request("区域过大，无法导出 CSV"));
    }
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    for row in top..=bottom {
        let record: Vec<String> = (left..=right)
            .map(|col| target.cell_text(row, col))
            .collect();
        writer
            .write_record(record)
            .map_err(|error| OfficeError::Io(error.to_string()))?;
    }
    let bytes = writer
        .into_inner()
        .map_err(|error| OfficeError::Io(error.to_string()))?;
    String::from_utf8(bytes).map_err(|error| OfficeError::Engine(error.to_string()))
}

/// Import a table as a new single-sheet workbook. Numbers and booleans become
/// typed cells, `=…` strings become formulas the engine recalculates.
pub fn csv_to_workbook(table: &CsvTable, sheet_name: &str) -> Result<Workbook, OfficeError> {
    let mut rows = Vec::new();
    if let Some(headers) = &table.headers {
        rows.push(headers.clone());
    }
    rows.extend(table.rows.iter().cloned());
    crate::rows_to_workbook(sheet_name, &rows)
}
