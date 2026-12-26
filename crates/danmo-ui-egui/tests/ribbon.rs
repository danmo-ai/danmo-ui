//! Office ribbon alignment and narrow-layout behaviour.

use danmo_ui_core::Icon;
use danmo_ui_egui::{ribbon_action, ribbon_bar, ribbon_divider, ribbon_group};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
fn ribbon_groups_share_one_action_and_caption_baseline() {
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([720.0, 180.0])
        .build_ui(move |ui| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            ribbon_bar(ui, |ui| {
                ribbon_group(ui, "历史", |ui| {
                    ribbon_action(ui, Icon::Undo, "撤销", true);
                    ribbon_action(ui, Icon::Redo, "恢复", true);
                });
                ribbon_divider(ui);
                ribbon_group(ui, "字体", |ui| {
                    ribbon_action(ui, Icon::Bold, "加粗", true);
                    ribbon_action(ui, Icon::Italic, "倾斜", true);
                    ribbon_action(ui, Icon::Underline, "下划线", true);
                    ribbon_action(ui, Icon::Strikethrough, "删除线", true);
                });
                ribbon_divider(ui);
                ribbon_group(ui, "对齐", |ui| {
                    ribbon_action(ui, Icon::AlignLeft, "左对齐", true);
                    ribbon_action(ui, Icon::AlignCenter, "居中", true);
                    ribbon_action(ui, Icon::AlignRight, "右对齐", true);
                });
            });
        });
    harness.run_steps(4);

    let caption_y =
        ["历史", "字体", "对齐"].map(|label| harness.get_by_label(label).rect().center().y);
    let action_y =
        ["撤销", "加粗", "左对齐"].map(|label| harness.get_by_label(label).rect().center().y);
    assert!(
        caption_y
            .windows(2)
            .all(|pair| (pair[0] - pair[1]).abs() < 0.5),
        "group captions drifted vertically: {caption_y:?}"
    );
    assert!(
        action_y
            .windows(2)
            .all(|pair| (pair[0] - pair[1]).abs() < 0.5),
        "group actions drifted vertically: {action_y:?}"
    );

    let first = caption_y;
    harness.run_steps(8);
    let settled =
        ["历史", "字体", "对齐"].map(|label| harness.get_by_label(label).rect().center().y);
    assert_eq!(first, settled, "ribbon must not grow between frames");
}
#[test]
fn narrow_ribbon_collapses_trailing_groups_into_overflow_menu() {
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([220.0, 180.0])
        .build_ui(move |ui| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            ribbon_bar(ui, |ui| {
                ribbon_group(ui, "历史", |ui| {
                    ribbon_action(ui, Icon::Undo, "撤销", true);
                    ribbon_action(ui, Icon::Redo, "恢复", true);
                });
                ribbon_divider(ui);
                ribbon_group(ui, "字体", |ui| {
                    ribbon_action(ui, Icon::Bold, "加粗", true);
                    ribbon_action(ui, Icon::Italic, "倾斜", true);
                    ribbon_action(ui, Icon::Underline, "下划线", true);
                    ribbon_action(ui, Icon::Strikethrough, "删除线", true);
                });
                ribbon_divider(ui);
                ribbon_group(ui, "对齐", |ui| {
                    ribbon_action(ui, Icon::AlignLeft, "左对齐", true);
                    ribbon_action(ui, Icon::AlignCenter, "居中", true);
                    ribbon_action(ui, Icon::AlignRight, "右对齐", true);
                });
            });
        });
    harness.run_steps(4);

    // The leading group stays inline; the overflow trigger appears.
    assert!(harness.get_by_label("撤销").rect().width() > 0.0);
    let more = harness.get_by_label("更多");
    assert!(more.rect().width() > 0.0, "overflow trigger missing");

    // Trailing groups are not inline until the menu opens.
    more.click();
    harness.run_steps(2);
    assert!(
        harness.get_by_label("左对齐").rect().width() > 0.0,
        "overflow group should render inside the menu"
    );
}
