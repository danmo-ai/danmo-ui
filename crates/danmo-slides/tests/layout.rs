//! Slides layout switching at the model and ribbon level.

use danmo_slides::{Presentation, SlidesView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const LAYOUTS: &[u8] = include_bytes!("../../../assets/samples/layouts.pptx");

fn section_layout(presentation: &Presentation) -> String {
    presentation
        .slide_layouts()
        .into_iter()
        .find(|layout| layout.name == "Section Header")
        .expect("section layout")
        .part_path
}

fn title_layout(presentation: &Presentation) -> String {
    presentation
        .slide_layouts()
        .into_iter()
        .find(|layout| layout.name == "Title Only")
        .expect("title layout")
        .part_path
}

#[test]
fn switches_slide_layout_and_persists() {
    let mut presentation = Presentation::from_bytes(LAYOUTS.to_vec()).expect("presentation");
    let layouts = presentation.slide_layouts();
    assert!(layouts.len() >= 2);
    let title = title_layout(&presentation);
    let section = section_layout(&presentation);
    assert_eq!(
        presentation.current_layout(0).as_deref(),
        Some(title.as_str())
    );
    let before = presentation.render_slide(0, 0.5).expect("render before");
    presentation
        .set_slide_layout(0, &section)
        .expect("switch layout");
    assert_eq!(
        presentation.current_layout(0).as_deref(),
        Some(section.as_str())
    );
    assert_eq!(
        presentation.current_layout(1).as_deref(),
        Some(title.as_str()),
        "other slides keep their layout"
    );
    let after = presentation.render_slide(0, 0.5).expect("render after");
    assert_ne!(before.0, after.0, "layout background changes the slide");
    let saved = presentation.save_bytes().expect("save");
    let mut reopened = Presentation::from_bytes(saved).expect("reopen");
    assert_eq!(
        reopened.current_layout(0).as_deref(),
        Some(section.as_str())
    );
    assert!(reopened
        .set_slide_layout(0, "ppt/slideLayouts/missing.xml")
        .is_err());
    reopened.set_slide_layout(0, &title).expect("switch back");
    assert_eq!(reopened.current_layout(0).as_deref(), Some(title.as_str()));
}

#[test]
fn ribbon_switches_slide_layout() {
    let mut installed = false;
    let view = SlidesView::from_bytes(LAYOUTS.to_vec()).expect("slides");
    let mut harness = Harness::builder()
        .with_size([1360.0, 760.0])
        .build_ui_state(
            move |ui, view: &mut SlidesView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    let section = section_layout(harness.state().presentation());
    harness.get_by_label("幻灯片设置").click();
    harness.run_steps(2);
    harness.get_by_label("Section Header").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().presentation().current_layout(0).as_deref(),
        Some(section.as_str())
    );
    assert!(harness.state().is_dirty());
    let saved = harness.state().presentation().save_bytes().expect("saved");
    let reopened = Presentation::from_bytes(saved).expect("reopen");
    assert_eq!(
        reopened.current_layout(0).as_deref(),
        Some(section.as_str())
    );
    harness.get_by_label("幻灯片设置").click();
    harness.run_steps(2);
    harness.get_by_label("Title Only").click();
    harness.run_steps(5);
    let title = harness
        .state()
        .presentation()
        .slide_layouts()
        .into_iter()
        .find(|layout| layout.name == "Title Only")
        .expect("title layout")
        .part_path;
    assert_eq!(
        harness.state().presentation().current_layout(0).as_deref(),
        Some(title.as_str())
    );
}
