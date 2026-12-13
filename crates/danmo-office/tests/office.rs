//! Round-trip coverage for the headless office layer: every family opens,
//! reads, edits, saves and reopens; renders decode; CSV converts both ways.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use danmo_office::{
    csv_to_workbook, export_pages, find_text, new_workbook, pdf_page_texts, pdf_search, read_csv,
    render_page, rows_to_workbook, sheet_data, sheet_to_csv, slide_outline, slides_outline,
    tables_to_workbook, write_csv, CsvTable, OfficeDocument, OfficeError, OfficeKind,
    RenderOptions, TextMatch,
};

fn sample(name: &str) -> PathBuf {
    danmo_office::sample_path(name)
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "danmo-office-{}-{}-{}",
            tag,
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn cell_text(workbook: &danmo_office::Workbook, sheet: usize, row: u32, col: u32) -> String {
    workbook.sheet(sheet).unwrap().cell_text(row, col)
}

fn assert_png(png: &[u8]) -> (u32, u32) {
    let image = image::load_from_memory(png).expect("PNG 应可解码");
    assert!(image.width() > 0 && image.height() > 0);
    (image.width(), image.height())
}

#[test]
fn opens_every_fixture_and_reports_info() {
    let word = OfficeDocument::open(sample("sample.docx")).unwrap();
    assert_eq!(word.kind(), OfficeKind::Word);
    let info = word.info();
    assert!(info.pages.unwrap() >= 1);
    assert!(info.paragraphs.unwrap() >= 7);
    assert!(info.tables.unwrap() >= 1);
    assert!(!word.plain_text().is_empty());

    let sheet = OfficeDocument::open(sample("sample.xlsx")).unwrap();
    let info = sheet.info();
    assert_eq!(info.sheets.len(), 2);
    assert!(info.sheets[0].used_cells > 0);
    assert_eq!(sheet.page_count(), None);

    let slides = OfficeDocument::open(sample("sample.pptx")).unwrap();
    let info = slides.info();
    assert_eq!(info.slides.len(), 2);
    assert!(info.slides[0].shapes >= 2);
    assert_eq!(slides.page_count(), Some(2));

    let pdf = OfficeDocument::open(sample("sample.pdf")).unwrap();
    assert_eq!(pdf.info().pages, Some(1));
    assert!(pdf.plain_text().contains("Danmo UI"));
}

#[test]
fn word_edit_save_and_reopen() {
    let mut document = OfficeDocument::open(sample("sample.docx")).unwrap();
    let word = document.as_word_mut().unwrap();
    let entries = word.paragraph_entries();
    assert_eq!(entries[0].style.as_deref(), Some("Title"));
    assert_eq!(entries[0].level, Some(0));
    let target = entries
        .iter()
        .find(|entry| entry.text.contains("这是一份用于验证"))
        .expect("示例段落应存在");
    word.set_paragraph_text(target.index, "改写后的段落内容")
        .unwrap();
    let bytes = document.save_bytes().unwrap();
    let reopened = danmo_office::WordDocument::from_bytes(bytes).unwrap();
    assert_eq!(
        reopened.paragraph_text(target.index).as_deref(),
        Some("改写后的段落内容")
    );
}

#[test]
fn word_paragraph_insert_delete_style_and_format() {
    let mut document = OfficeDocument::open(sample("sample.docx")).unwrap();
    let word = document.as_word_mut().unwrap();
    word.insert_paragraph(0, true, "新首段").unwrap();
    assert_eq!(word.paragraph_entries()[0].text, "新首段");
    word.delete_paragraph(0).unwrap();
    assert_ne!(word.paragraph_entries()[0].text, "新首段");

    word.set_paragraph_style(1, "Heading2").unwrap();
    assert_eq!(
        word.paragraph_entries()[1].style.as_deref(),
        Some("Heading2")
    );
    word.format_paragraph(2, Some(true), Some(false), Some("center"))
        .unwrap();
    let bytes = word.save_bytes().unwrap();
    let reopened = danmo_office::WordDocument::from_bytes(bytes).unwrap();
    assert_eq!(
        reopened.paragraph_entries()[1].style.as_deref(),
        Some("Heading2")
    );
}

#[test]
fn word_render_and_export_pages() {
    let document = OfficeDocument::open(sample("sample.docx")).unwrap();
    let image = document.render_page(0, RenderOptions::default()).unwrap();
    let (width, height) = assert_png(&image.png);
    assert_eq!((width, height), (image.width, image.height));

    let dir = TempDir::new("word-export");
    let paths = export_pages(&document, dir.path(), RenderOptions::default()).unwrap();
    assert_eq!(paths.len(), document.page_count().unwrap());
    for path in &paths {
        assert!(path.is_file());
        assert_png(&std::fs::read(path).unwrap());
    }
}

#[test]
fn sheet_read_edit_formula_save_reopen() {
    let mut document = OfficeDocument::open(sample("sample.xlsx")).unwrap();
    let data = sheet_data(document.as_sheet().unwrap(), 0, None, 100).unwrap();
    assert!(!data.cells.is_empty());
    assert!(!data.truncated);
    let formula = data
        .cells
        .iter()
        .find(|cell| cell.input.starts_with('='))
        .expect("示例工作簿含公式");
    assert!(formula.display.contains('3'));

    let workbook = document.as_sheet_mut().unwrap();
    workbook
        .edit_cells(0, &[(0, 0, "42".to_owned()), (0, 1, "=A1*2".to_owned())])
        .unwrap();
    let bytes = document.save_bytes().unwrap();
    let reopened = danmo_office::Workbook::from_bytes(bytes).unwrap();
    assert_eq!(cell_text(&reopened, 0, 0, 0), "42");
    assert_eq!(cell_text(&reopened, 0, 0, 1), "84");
}

#[test]
fn sheet_structure_and_number_format_range() {
    let mut document = OfficeDocument::open(sample("sample.xlsx")).unwrap();
    let workbook = document.as_sheet_mut().unwrap();
    workbook.insert_rows(0, 0, 1).unwrap();
    workbook.merge_cells(0, 0, 0, 0, 1).unwrap();
    workbook
        .set_number_format_range(0, 1, 0, 1, 1, danmo_office::NumberFormatMutation::Percent)
        .unwrap();
    workbook
        .patch_style_range(
            0,
            1,
            0,
            1,
            1,
            danmo_office::StylePatch {
                bold: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
    let bytes = document.save_bytes().unwrap();
    let reopened = danmo_office::Workbook::from_bytes(bytes).unwrap();
    let sheet = reopened.sheet(0).unwrap();
    assert!(sheet.merges.contains(&(0, 0, 0, 1)));
    // 插入一行后，原 A1 的内容落在 A2。
    assert!(!sheet.cell_text(1, 0).is_empty());
}

#[test]
fn sheet_csv_export_and_import_round_trip() {
    let document = OfficeDocument::open(sample("sample.xlsx")).unwrap();
    let csv = sheet_to_csv(document.as_sheet().unwrap(), 0).unwrap();
    let table = read_csv(csv.as_bytes(), false).unwrap();
    assert_eq!(table.rows.len(), 6);
    assert!(table.rows.iter().all(|row| row.len() == 3));

    let workbook = csv_to_workbook(&table, "导入").unwrap();
    let bytes = workbook.save_bytes().unwrap();
    let reopened = danmo_office::Workbook::from_bytes(bytes).unwrap();
    assert_eq!(reopened.sheet(0).unwrap().name, "导入");
    assert_eq!(
        cell_text(&reopened, 0, 0, 0),
        cell_text(document.as_sheet().unwrap(), 0, 0, 0)
    );
}

#[test]
fn sheet_range_csv_window() {
    let document = OfficeDocument::open(sample("sample.xlsx")).unwrap();
    let workbook = document.as_sheet().unwrap();
    let full = sheet_to_csv(workbook, 0).unwrap();
    let window = danmo_office::sheet_range_to_csv(workbook, 0, (1, 0, 2, 1)).unwrap();
    let full = read_csv(full.as_bytes(), false).unwrap();
    let window = read_csv(window.as_bytes(), false).unwrap();
    let expected: Vec<Vec<String>> = full.rows[1..3]
        .iter()
        .map(|row| row[..2].to_vec())
        .collect();
    assert_eq!(window.rows, expected);
    assert!(matches!(
        danmo_office::sheet_range_to_csv(workbook, 0, (2, 0, 1, 1)),
        Err(OfficeError::InvalidRequest(_))
    ));
}

#[test]
fn csv_quoting_round_trip() {
    let table = CsvTable {
        headers: Some(vec!["名称".to_owned(), "备注".to_owned()]),
        rows: vec![
            vec!["苹果,红".to_owned(), "他说\"好\"".to_owned()],
            vec!["香蕉".to_owned(), "第一行\n第二行".to_owned()],
            vec!["007".to_owned(), "true".to_owned()],
        ],
    };
    let bytes = write_csv(&table).unwrap();
    let parsed = read_csv(&bytes, true).unwrap();
    assert_eq!(parsed, table);
}

#[test]
fn csv_import_types_and_formulas() {
    let table = CsvTable {
        headers: Some(vec![
            "名称".to_owned(),
            "数量".to_owned(),
            "翻倍".to_owned(),
        ]),
        rows: vec![
            vec!["苹果".to_owned(), "3".to_owned(), "=B2*2".to_owned()],
            vec!["007".to_owned(), "0.5".to_owned(), "true".to_owned()],
        ],
    };
    let workbook = csv_to_workbook(&table, "数据").unwrap();
    assert_eq!(cell_text(&workbook, 0, 1, 1), "3");
    assert_eq!(cell_text(&workbook, 0, 1, 2), "6");
    assert_eq!(cell_text(&workbook, 0, 2, 0), "007");
    assert_eq!(cell_text(&workbook, 0, 2, 2), "TRUE");
    let bytes = workbook.save_bytes().unwrap();
    let reopened = danmo_office::Workbook::from_bytes(bytes).unwrap();
    assert_eq!(cell_text(&reopened, 0, 1, 2), "6");
}

#[test]
fn slides_outline_edit_save_reopen() {
    let mut document = OfficeDocument::open(sample("sample.pptx")).unwrap();
    let outlines = slides_outline(document.as_slides().unwrap());
    assert_eq!(outlines.len(), 2);
    let story = outlines[0]
        .shapes
        .iter()
        .find_map(|shape| shape.story.clone())
        .expect("首屏应有文本");
    let presentation = document.as_slides_mut().unwrap();
    presentation
        .set_story_lines(&story.0, &["替换后的标题".to_owned()])
        .unwrap();
    let bytes = document.save_bytes().unwrap();
    let reopened = danmo_office::Presentation::from_bytes(bytes).unwrap();
    let outline = slide_outline(&reopened, 0).unwrap();
    assert!(outline.shapes.iter().any(|shape| shape
        .story
        .as_ref()
        .is_some_and(|(_, text)| text.contains("替换后的标题"))));
}

#[test]
fn slides_slide_operations_and_render() {
    let mut document = OfficeDocument::open(sample("sample.pptx")).unwrap();
    let presentation = document.as_slides_mut().unwrap();
    presentation.insert_slide(0).unwrap();
    assert_eq!(presentation.slide_count(), 3);
    presentation.duplicate_slide(0).unwrap();
    assert_eq!(presentation.slide_count(), 4);
    presentation.move_slide(0, 2).unwrap();
    presentation.delete_slide(0).unwrap();
    assert_eq!(presentation.slide_count(), 3);
    let bytes = document.save_bytes().unwrap();
    let reopened = danmo_office::Presentation::from_bytes(bytes).unwrap();
    assert_eq!(reopened.slide_count(), 3);

    let image = render_page(&document, 0, RenderOptions::scale(0.5)).unwrap();
    assert_png(&image.png);
    let dir = TempDir::new("slides-export");
    let paths = export_pages(&document, dir.path(), RenderOptions::scale(0.5)).unwrap();
    assert_eq!(paths.len(), 3);
}

#[test]
fn pdf_read_search_render_and_no_edit() {
    let document = OfficeDocument::open(sample("sample.pdf")).unwrap();
    let pages = pdf_page_texts(document.as_pdf().unwrap());
    assert_eq!(pages.len(), 1);
    assert!(pages[0].text.contains("Danmo UI"));

    let hits = pdf_search(document.as_pdf().unwrap(), "Danmo", 10);
    assert!(!hits.is_empty());
    assert_eq!(hits[0].page, 0);
    assert!(hits[0].snippet.contains("Danmo"));

    let matches = find_text(&document, "danmo ui");
    assert!(matches
        .iter()
        .any(|hit| matches!(hit, TextMatch::PdfPage { page: 0, count } if *count >= 1)));

    let image = render_page(&document, 0, RenderOptions::width(800.0)).unwrap();
    let (width, _) = assert_png(&image.png);
    assert!((790..=810).contains(&width));

    assert!(matches!(
        document.save_bytes(),
        Err(OfficeError::UnsupportedOperation(_))
    ));
    let dir = TempDir::new("pdf-save");
    assert!(matches!(
        document.save_to(dir.path().join("copy.pdf")),
        Err(OfficeError::UnsupportedOperation(_))
    ));
}

#[test]
fn find_text_addresses_each_family() {
    let word = OfficeDocument::open(sample("sample.docx")).unwrap();
    let matches = find_text(&word, "迁移要点");
    assert!(matches
        .iter()
        .any(|hit| matches!(hit, TextMatch::WordParagraph { .. })));

    let sheet = OfficeDocument::open(sample("sample.xlsx")).unwrap();
    let matches = find_text(&sheet, "合计");
    assert!(matches
        .iter()
        .any(|hit| matches!(hit, TextMatch::SheetCell { .. })));

    let slides = OfficeDocument::open(sample("sample.pptx")).unwrap();
    let matches = find_text(&slides, "Danmo");
    assert!(matches
        .iter()
        .any(|hit| matches!(hit, TextMatch::SlidesStory { .. })));
}

#[test]
fn unsupported_formats_and_sheet_render() {
    assert_eq!(OfficeKind::from_path("a.docx"), Some(OfficeKind::Word));
    assert_eq!(OfficeKind::from_path("a.XLSX"), Some(OfficeKind::Sheet));
    assert_eq!(OfficeKind::from_path("a.pptx"), Some(OfficeKind::Slides));
    assert_eq!(OfficeKind::from_path("a.pdf"), Some(OfficeKind::Pdf));
    assert_eq!(OfficeKind::from_path("a.doc"), None);
    assert_eq!(OfficeKind::from_path("a.csv"), None);

    let error = OfficeDocument::open("legacy.doc").unwrap_err();
    assert!(matches!(error, OfficeError::UnsupportedFormat(_)));

    let sheet = OfficeDocument::open(sample("sample.xlsx")).unwrap();
    assert!(matches!(
        sheet.render_page(0, RenderOptions::default()),
        Err(OfficeError::UnsupportedOperation(_))
    ));
    assert!(matches!(
        export_pages(&sheet, std::env::temp_dir(), RenderOptions::default()),
        Err(OfficeError::UnsupportedOperation(_))
    ));
}

#[test]
fn new_workbooks_from_rows_and_tables() {
    let empty = new_workbook("空白").unwrap();
    assert_eq!(empty.sheet_count(), 1);
    assert_eq!(empty.sheet(0).unwrap().name, "空白");

    let rows = vec![
        vec!["项目".to_owned(), "值".to_owned()],
        vec!["甲".to_owned(), "10".to_owned()],
        vec!["乙".to_owned(), "20".to_owned()],
        vec!["合计".to_owned(), "=SUM(B2:B3)".to_owned()],
    ];
    let workbook = rows_to_workbook("单表", &rows).unwrap();
    assert_eq!(cell_text(&workbook, 0, 3, 1), "30");

    let multi = tables_to_workbook(&[("第一", &rows), ("第二", &[])]).unwrap();
    assert_eq!(multi.sheet_count(), 2);
    assert_eq!(multi.sheet(1).unwrap().name, "第二");
    let bytes = multi.save_bytes().unwrap();
    let reopened = danmo_office::Workbook::from_bytes(bytes).unwrap();
    assert_eq!(reopened.sheet_count(), 2);
    assert_eq!(cell_text(&reopened, 0, 3, 1), "30");
}

#[test]
fn save_to_is_explicit_and_leaves_source_intact() {
    let path = sample("sample.docx");
    let before = std::fs::read(&path).unwrap();
    let mut document = OfficeDocument::open(&path).unwrap();
    document
        .as_word_mut()
        .unwrap()
        .set_paragraph_text(0, "另存的标题")
        .unwrap();
    let dir = TempDir::new("save-to");
    let target = dir.path().join("copy.docx");
    document.save_to(&target).unwrap();
    assert!(target.is_file());
    let reopened = OfficeDocument::open(&target).unwrap();
    assert_eq!(
        reopened.as_word().unwrap().paragraph_text(0).as_deref(),
        Some("另存的标题")
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);
}
