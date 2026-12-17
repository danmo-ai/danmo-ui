//! PDF link annotations through the PDF surface.

use danmo_pdf::{PdfDocument, PdfLinkTarget, PdfView};
use egui::OutputCommand;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn pdf_with_links() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 7 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents 4 0 R /Annots [5 0 R 6 0 R 9 0 R] >>".to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [20 150 120 170] /Border [0 0 0] /A << /S /URI /URI (https://example.com/docs) >> >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [20 100 120 120] /Border [0 0 0] /A << /S /URI /URI (javascript:alert(1)) >> >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents 8 0 R >>".to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [20 40 120 60] /Border [0 0 0] /Dest [7 0 R /Fit] >>".to_owned(),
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
fn extracts_external_and_internal_links() {
    let document = PdfDocument::from_bytes(pdf_with_links()).expect("pdf");
    let links = document.page_links(0);
    assert_eq!(
        links.len(),
        2,
        "only http/https/mailto and internal dest links are exposed"
    );
    assert_eq!(
        links[0].target,
        PdfLinkTarget::Url("https://example.com/docs".to_owned())
    );
    let rect = links[0].rect;
    assert!((rect[0] - 20.0).abs() < 0.5);
    assert!((rect[1] - 30.0).abs() < 0.5);
    assert!((rect[2] - 120.0).abs() < 0.5);
    assert!((rect[3] - 50.0).abs() < 0.5);
    assert_eq!(links[1].target, PdfLinkTarget::Page(1));
    let rect = links[1].rect;
    assert!((rect[1] - 140.0).abs() < 0.5);
    assert!((rect[3] - 160.0).abs() < 0.5);
    assert!(document.page_links(1).is_empty());
}

#[test]
fn clicking_pdf_link_opens_url() {
    let mut installed = false;
    let view = PdfView::new(PdfDocument::from_bytes(pdf_with_links()).expect("pdf"));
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
    harness
        .get_by_label_contains("https://example.com/docs")
        .click();
    harness.step();
    let opened =
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                OutputCommand::OpenUrl(open) => Some((open.url.clone(), open.new_tab)),
                _ => None,
            });
    assert_eq!(opened, Some(("https://example.com/docs".to_owned(), true)));
}

#[test]
fn clicking_internal_pdf_link_jumps_to_page() {
    let mut installed = false;
    let view = PdfView::new(PdfDocument::from_bytes(pdf_with_links()).expect("pdf"));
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
    harness.get_by_label_contains("跳转到第 2 页").click();
    harness.run_steps(8);
    assert_eq!(harness.state().current_page(), 1);
}
