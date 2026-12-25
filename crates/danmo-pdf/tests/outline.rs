//! PDF outline parsing and navigation.

use danmo_pdf::{PdfDocument, PdfOutlineItem, PdfSidebarTab, PdfView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn pdf_with_outline() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 6 0 R /Names << /Dests 10 0 R >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents 5 0 R >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents 5 0 R >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /Type /Outlines /First 7 0 R /Last 9 0 R /Count 3 >>".to_owned(),
        "<< /Title (Chapter One) /Parent 6 0 R /Next 9 0 R /First 8 0 R /Last 8 0 R /Count 1 /Dest [3 0 R /Fit] >>"
            .to_owned(),
        "<< /Title (Section 1.1) /Parent 7 0 R /Dest [4 0 R /XYZ 0 200 0] >>".to_owned(),
        "<< /Title (Chapter Two) /Parent 6 0 R /Prev 7 0 R /A << /S /GoTo /D (intro) >> >>"
            .to_owned(),
        "<< /Names [(intro) [4 0 R /Fit]] >>".to_owned(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, object).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn extracts_nested_outline_with_page_targets() {
    let document = PdfDocument::from_bytes(pdf_with_outline()).expect("pdf");
    let outline = document.outline();
    assert_eq!(outline.len(), 2);
    assert_eq!(
        outline[0],
        PdfOutlineItem {
            title: "Chapter One".to_owned(),
            page: Some(0),
            children: vec![PdfOutlineItem {
                title: "Section 1.1".to_owned(),
                page: Some(1),
                children: Vec::new(),
            }],
        }
    );
    assert_eq!(outline[1].title, "Chapter Two");
    assert_eq!(outline[1].page, Some(1));
}

#[test]
fn clicking_outline_item_jumps_to_page() {
    let mut installed = false;
    let view = PdfView::new(PdfDocument::from_bytes(pdf_with_outline()).expect("pdf"));
    let mut harness = Harness::builder().with_size([760.0, 560.0]).build_ui_state(
        move |ui, view: &mut PdfView| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            view.show(ui);
        },
        view,
    );
    harness.run_steps(4);
    harness.get_by_label("文档大纲").click();
    harness.run_steps(3);
    assert_eq!(harness.state().sidebar_tab(), PdfSidebarTab::Outline);
    harness.get_by_label_contains("Section 1.1").click();
    harness.run_steps(10);
    assert_eq!(harness.state().current_page(), 1);
    assert_eq!(harness.state().sidebar_tab(), PdfSidebarTab::Outline);
}

#[test]
fn compact_pane_opens_search_from_the_icon() {
    let mut installed = false;
    let view = PdfView::from_bytes(include_bytes!("../../../assets/samples/sample.pdf").to_vec())
        .expect("pdf");
    let mut harness = Harness::builder().with_size([640.0, 700.0]).build_ui_state(
        move |ui, view: &mut PdfView| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            view.show(ui);
        },
        view,
    );
    harness.run_steps(4);
    assert!(harness.query_by_label("搜索 PDF 文本").is_none());
    harness.get_by_label("搜索 PDF").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("搜索 PDF 文本").is_some());
}
