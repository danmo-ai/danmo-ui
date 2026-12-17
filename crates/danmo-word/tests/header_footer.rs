//! Word header / footer editing through the ribbon.

use danmo_word::WordView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_edits_header_and_footer_text() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let mut harness = Harness::builder()
        .with_size([1320.0, 720.0])
        .build_ui_state(
            move |ui, view: &mut WordView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    harness.get_by_label("页眉页脚").click();
    harness.run_steps(2);
    harness.get_by_label("编辑页眉").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "页眉")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "页眉")
        .type_text("Danmo Header");
    harness.run_steps(2);
    harness.get_by_label("应用").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().header_text().as_deref(),
        Some("Danmo Header")
    );
    assert!(harness.state().is_dirty());
    harness.get_by_label("页眉页脚").click();
    harness.run_steps(2);
    harness.get_by_label("编辑页脚").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "页脚")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "页脚")
        .type_text("Danmo Footer");
    harness.run_steps(2);
    harness.get_by_label("应用").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().footer_text().as_deref(),
        Some("Danmo Footer")
    );
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}

#[test]
fn ribbon_edits_even_page_header_and_disables_even_odd() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let mut harness = Harness::builder()
        .with_size([1320.0, 720.0])
        .build_ui_state(
            move |ui, view: &mut WordView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    harness.get_by_label("页眉页脚").click();
    harness.run_steps(2);
    harness.get_by_label("编辑偶数页页眉").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "偶数页页眉")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "偶数页页眉")
        .type_text("Even Header");
    harness.run_steps(2);
    harness.get_by_label("应用").click();
    harness.run_steps(5);
    assert!(harness.state().document().even_odd_headers());
    assert_eq!(
        harness
            .state()
            .document()
            .even_page_header_text()
            .as_deref(),
        Some("Even Header")
    );
    harness.get_by_label("页眉页脚").click();
    harness.run_steps(2);
    harness.get_by_label("关闭奇偶页不同").click();
    harness.run_steps(5);
    assert!(!harness.state().document().even_odd_headers());
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}

#[test]
fn ribbon_edits_first_page_header_and_disables_title_page() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let mut harness = Harness::builder()
        .with_size([1320.0, 720.0])
        .build_ui_state(
            move |ui, view: &mut WordView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    harness.get_by_label("页眉页脚").click();
    harness.run_steps(2);
    harness.get_by_label("编辑首页页眉").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "首页页眉")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "首页页眉")
        .type_text("First Header");
    harness.run_steps(2);
    harness.get_by_label("应用").click();
    harness.run_steps(5);
    assert!(harness.state().document().title_page());
    assert_eq!(
        harness
            .state()
            .document()
            .first_page_header_text()
            .as_deref(),
        Some("First Header")
    );
    harness.get_by_label("页眉页脚").click();
    harness.run_steps(2);
    harness.get_by_label("关闭首页不同").click();
    harness.run_steps(5);
    assert!(!harness.state().document().title_page());
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}
