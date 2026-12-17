//! Markdown fenced code search highlighting.

use std::cell::RefCell;
use std::rc::Rc;

use danmo_markdown::MarkdownView;
use egui_kittest::Harness;

const SOURCE: &str = "Body\n\n```rust\nlet alpha = 1;\nlet alpha = 2;\n```\n";

#[test]
fn search_counts_and_repaints_code_block_matches() {
    let mut view = MarkdownView::new(SOURCE);
    view.set_search("alpha");
    let view = Rc::new(RefCell::new(view));
    let rendered = view.clone();
    let mut harness = Harness::builder()
        .with_size([640.0, 360.0])
        .build_ui(move |ui| {
            danmo_ui_egui::install(ui.ctx());
            rendered.borrow_mut().show(ui);
        });
    harness.run_steps(4);
    assert_eq!(view.borrow().search_hits(), 2);
    assert_eq!(view.borrow().search_index(), 0);
    let first = harness.render().expect("render first code match");
    view.borrow_mut().search_next();
    harness.run_steps(4);
    let second = harness.render().expect("render second code match");
    assert_ne!(first.as_raw(), second.as_raw());
}
