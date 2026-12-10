//! Tool card disclosure and action-link behaviour.

use std::cell::Cell;
use std::rc::Rc;

use danmo_shell_egui::{ToolCard, ToolStatus};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn harness(linked: Rc<Cell<bool>>) -> Harness<'static, ()> {
    let mut installed = false;
    Harness::builder().build_ui(move |ui| {
        if !installed {
            danmo_ui_egui::install(ui.ctx());
            installed = true;
        }
        let result = ToolCard::new("test-read", "read_file")
            .status(ToolStatus::Completed)
            .summary("src/lib.rs")
            .preview("已读取 128 行")
            .link("查看文件")
            .show(ui, |ui| {
                ui.label("工具输出");
            });
        if result.link_clicked {
            linked.set(true);
        }
    })
}

#[test]
fn header_toggles_the_body() {
    let mut harness = harness(Rc::new(Cell::new(false)));
    harness.run();
    assert!(harness.query_by_label("工具输出").is_none());

    harness.get_by_label("read_file").click();
    harness.run();
    assert!(harness.query_by_label("工具输出").is_some());

    harness.get_by_label("read_file").click();
    harness.run();
    assert!(harness.query_by_label("工具输出").is_none());
}

#[test]
fn action_link_does_not_toggle_the_body() {
    let linked = Rc::new(Cell::new(false));
    let mut harness = harness(linked.clone());
    harness.run();

    harness.get_by_label("查看文件").click();
    harness.run();

    assert!(linked.get(), "the link reports its own click");
    assert!(
        harness.query_by_label("工具输出").is_none(),
        "clicking the link must not expand the card"
    );
}
