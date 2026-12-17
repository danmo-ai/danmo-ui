//! Markdown links open in a new tab.

use danmo_markdown::MarkdownView;
use egui::{OutputCommand, Pos2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
fn clicking_inline_link_opens_url() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([640.0, 240.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new("[Danmo 文档](https://example.com/docs)")
            });
            view.show(ui);
        });
    harness.run_steps(3);
    let rect = harness.get_by_label("Danmo 文档").rect();
    let pos = Pos2::new(rect.center().x, rect.center().y);
    harness.hover_at(pos);
    harness.step();
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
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
fn script_links_are_not_clickable() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([640.0, 240.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new("[bad](javascript:alert(1))")
            });
            view.show(ui);
        });
    harness.run_steps(3);
    let rect = harness.get_by_label("bad").rect();
    let pos = Pos2::new(rect.center().x, rect.center().y);
    harness.hover_at(pos);
    harness.step();
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
    let opened =
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                _ => None,
            });
    assert_eq!(opened, None);
}
