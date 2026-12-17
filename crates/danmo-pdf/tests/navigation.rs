//! PDF page jump input and full-document text copy.

use danmo_pdf::PdfView;
use egui::{Key, Modifiers, Role};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pdf");

fn two_page_pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents 5 0 R >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents 5 0 R >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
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
fn toolbar_jumps_to_typed_page() {
    let view = PdfView::from_bytes(two_page_pdf()).expect("pdf");
    assert_eq!(view.page_count(), 2);
    let mut installed = false;
    let mut harness = Harness::builder().with_size([900.0, 680.0]).build_ui_state(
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
        .get_by_role_and_label(Role::TextInput, "页码")
        .click();
    harness.run_steps(1);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness
        .get_by_role_and_label(Role::TextInput, "页码")
        .type_text("2");
    harness.run_steps(2);
    let value = harness
        .get_by_role_and_label(Role::TextInput, "页码")
        .value();
    assert_eq!(value.as_deref(), Some("2"));
    harness
        .get_by_role_and_label(Role::TextInput, "搜索 PDF 文本")
        .click();
    harness.run_steps(10);
    assert_eq!(harness.state().current_page(), 1);
}

#[test]
fn full_text_joins_every_page() {
    let view = PdfView::from_bytes(SAMPLE.to_vec()).expect("pdf");
    let text = view.full_text();
    assert!(!text.trim().is_empty());
    assert!(text.contains(&view.page_text(0).plain_text()));
}
