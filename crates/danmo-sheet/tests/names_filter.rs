//! Sheet defined names and auto-filter through the ribbon.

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
fn ribbon_defines_and_deletes_named_ranges() {
    let view = SheetView::from_bytes(SAMPLE.to_vec()).expect("sheet");
    let mut harness = build_harness(view);
    harness.run_steps(3);
    harness.state_mut().select_range(1, 0, 2, 1);
    harness.run_steps(2);
    harness.get_by_label("工作表").click();
    harness.run_steps(2);
    harness.get_by_label("命名区域…").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "区域名称")
        .click();
    harness.run_steps(1);
    harness
        .get_by_role_and_label(egui::Role::TextInput, "区域名称")
        .type_text("Total");
    harness.run_steps(2);
    harness.get_by_label("定义选区名称").click();
    harness.run_steps(4);
    let names = harness.state().workbook().defined_names();
    let total = names
        .iter()
        .find(|name| name.name == "Total")
        .expect("Total defined");
    assert!(
        total.refers_to.ends_with("!$A$2:$B$3"),
        "{}",
        total.refers_to
    );
    assert!(harness
        .query_all_by_label_contains("Total →")
        .next()
        .is_some());
    harness.get_by_label("删除名称：Total").click();
    harness.run_steps(4);
    assert!(!harness
        .state()
        .workbook()
        .defined_names()
        .iter()
        .any(|name| name.name == "Total"));
    harness.get_by_label("关闭命名区域").click();
    harness.run_steps(2);
    assert!(harness
        .query_all_by_label_contains("定义选区名称")
        .next()
        .is_none());
}

#[test]
fn ribbon_enables_and_clears_auto_filter() {
    let view = SheetView::from_bytes(SAMPLE.to_vec()).expect("sheet");
    let mut harness = build_harness(view);
    harness.run_steps(3);
    harness.state_mut().select_range(0, 0, 3, 1);
    harness.run_steps(2);
    harness.get_by_label("插入或删除行列").click();
    harness.run_steps(2);
    harness.get_by_label("启用自动筛选").click();
    harness.run_steps(4);
    assert_eq!(
        harness.state().workbook().auto_filter(0),
        Some((0, 0, 3, 1))
    );
    assert!(harness.state().is_dirty());
    harness.get_by_label("插入或删除行列").click();
    harness.run_steps(2);
    harness.get_by_label("取消自动筛选").click();
    harness.run_steps(4);
    assert_eq!(harness.state().workbook().auto_filter(0), None);
}
