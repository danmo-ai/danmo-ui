//! Sheet find bar navigation.

use danmo_sheet::{SheetView, Workbook};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.xlsx");

#[test]
fn find_bar_opens_navigates_and_closes() {
    let mut installed = false;
    let view = SheetView::from_bytes(SAMPLE.to_vec()).expect("sheet");
    let mut harness = Harness::builder()
        .with_size([1100.0, 720.0])
        .build_ui_state(
            move |ui, view: &mut SheetView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    harness.get_by_label("查找").click();
    harness.run_steps(2);
    assert!(harness.state().search_open());
    harness.state_mut().set_search("e");
    harness.run_steps(2);
    let total = harness.state().search_hits();
    assert!(total > 1);
    assert!(harness
        .query_all_by_label_contains(&format!("1/{total}"))
        .next()
        .is_some());
    harness.get_by_label("下一个匹配").click();
    harness.run_steps(2);
    assert_eq!(harness.state().search_index(), 1);
    harness.get_by_label("上一个匹配").click();
    harness.run_steps(2);
    assert_eq!(harness.state().search_index(), 0);
    harness.get_by_label("关闭查找").click();
    harness.run_steps(2);
    assert!(!harness.state().search_open());
}

#[test]
fn find_bar_replaces_the_current_text_cell() {
    let mut installed = false;
    let view = SheetView::from_bytes(SAMPLE.to_vec()).expect("sheet");
    let mut harness = Harness::builder()
        .with_size([1120.0, 720.0])
        .build_ui_state(
            move |ui, view: &mut SheetView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    harness.get_by_label("查找").click();
    harness.run_steps(2);
    harness.state_mut().set_search("claude");
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "替换为")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "替换为")
        .type_text("MODEL");
    harness.run_steps(2);
    harness.get_by_label("替换当前").click();
    harness.run_steps(3);
    assert_eq!(harness.state().selected_text(), "MODEL-sonnet-4.6");
    assert!(harness
        .query_all_by_label_contains("已替换 1 处")
        .next()
        .is_some());
}

#[test]
fn find_bar_case_sensitive_toggle_controls_search_and_replace() {
    let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("sheet");
    workbook
        .edit_cells(
            0,
            &[
                (15, 0, "CaseProbe".to_owned()),
                (16, 0, "caseprobe".to_owned()),
            ],
        )
        .expect("seed");
    let view = SheetView::new(workbook);
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([1120.0, 720.0])
        .build_ui_state(
            move |ui, view: &mut SheetView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    harness.get_by_label("查找").click();
    harness.run_steps(2);
    harness.state_mut().set_search("caseprobe");
    harness.run_steps(2);
    assert_eq!(harness.state().search_hits(), 2);
    harness.get_by_label("区分大小写").click();
    harness.run_steps(3);
    assert!(harness.state().search_case_sensitive());
    assert_eq!(harness.state().search_hits(), 1);
    assert_eq!(harness.state().selected_cell(), (16, 0));
    harness
        .get_by_role_and_label(egui::Role::TextInput, "替换为")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "替换为")
        .type_text("done");
    harness.run_steps(2);
    harness.get_by_label("替换当前").click();
    harness.run_steps(3);
    let sheet = harness.state().workbook().sheet(0).expect("sheet");
    assert_eq!(sheet.cell_text(16, 0), "done");
    assert_eq!(sheet.cell_text(15, 0), "CaseProbe");
    harness.get_by_label("区分大小写").click();
    harness.run_steps(3);
    assert!(!harness.state().search_case_sensitive());
    assert_eq!(harness.state().search_hits(), 1);
}
