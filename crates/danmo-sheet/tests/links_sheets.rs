//! Sheet hyperlinks and worksheet tab management through the ribbon.

use danmo_sheet::SheetView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.xlsx");

fn build_harness(view: SheetView) -> Harness<'static, SheetView> {
    let mut installed = false;
    Harness::builder()
        .with_size([1400.0, 720.0])
        .build_ui_state(
            move |ui, view: &mut SheetView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        )
}

#[test]
fn ribbon_inserts_and_removes_hyperlink() {
    let view = SheetView::from_bytes(SAMPLE.to_vec()).expect("sheet");
    let mut harness = build_harness(view);
    harness.run_steps(3);
    harness.state_mut().select_range(7, 0, 7, 0);
    harness.run_steps(2);
    harness.get_by_label("超链接").click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "链接文字")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "链接文字")
        .type_text("Danmo");
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "链接地址")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "链接地址")
        .type_text("https://example.com/docs");
    harness.run_steps(2);
    harness.get_by_label("插入链接").click();
    harness.run_steps(4);
    let sheet = harness.state().workbook().sheet(0).expect("sheet");
    assert_eq!(
        sheet.hyperlink_at(7, 0).map(|link| link.target.as_str()),
        Some("https://example.com/docs")
    );
    assert_eq!(sheet.cell_text(7, 0), "Danmo");
    harness.get_by_label("移除链接").click();
    harness.run_steps(4);
    assert!(harness.state().workbook().hyperlink_at(0, 7, 0).is_none());
}

#[test]
fn sheet_menu_manages_tabs() {
    let view = SheetView::from_bytes(SAMPLE.to_vec()).expect("sheet");
    let original = view.workbook().sheet_count();
    let mut harness = build_harness(view);
    harness.run_steps(3);
    harness.get_by_label("工作表").click();
    harness.run_steps(2);
    harness.get_by_label("新建工作表").click();
    harness.run_steps(4);
    assert_eq!(harness.state().workbook().sheet_count(), original + 1);
    assert_eq!(harness.state().active_sheet(), original);
    harness.get_by_label("工作表").click();
    harness.run_steps(2);
    harness.get_by_label("重命名当前表").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "工作表名称")
        .click();
    harness.run_steps(1);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "工作表名称")
        .type_text("汇总");
    harness.run_steps(2);
    harness.get_by_label("重命名").click();
    harness.run_steps(4);
    assert_eq!(
        harness
            .state()
            .workbook()
            .sheet(original)
            .expect("sheet")
            .name,
        "汇总"
    );
    harness.get_by_label("工作表").click();
    harness.run_steps(2);
    harness.get_by_label("向左移动").click();
    harness.run_steps(4);
    assert_eq!(harness.state().active_sheet(), original - 1);
    assert_eq!(
        harness
            .state()
            .workbook()
            .sheet(original - 1)
            .expect("sheet")
            .name,
        "汇总"
    );
    harness.get_by_label("工作表").click();
    harness.run_steps(2);
    harness.get_by_label("删除当前表").click();
    harness.run_steps(4);
    assert_eq!(harness.state().workbook().sheet_count(), original);
}
