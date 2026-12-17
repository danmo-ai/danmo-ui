//! Word paragraph tab stops through the ribbon.

use danmo_word::{WordTabAlignment, WordTabLeader, WordView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_adds_and_clears_tab_stops() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let index = view
        .document()
        .paragraph_entries()
        .into_iter()
        .find(|entry| !entry.text.trim().is_empty())
        .expect("paragraph")
        .index;
    let mut harness = Harness::builder()
        .with_size([1280.0, 720.0])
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
    assert!(harness.state_mut().edit_paragraph(index));
    harness.run_steps(4);
    harness.get_by_label("缩进").click();
    harness.run_steps(2);
    harness.get_by_label("制表位 72 pt").click();
    harness.run_steps(5);
    let stops = harness.state().document().paragraph_tab_stops(index);
    assert_eq!(stops.len(), 1);
    assert_eq!(stops[0].position, 72.0);
    assert_eq!(stops[0].alignment, WordTabAlignment::Left);
    assert_eq!(stops[0].leader, WordTabLeader::None);
    harness.get_by_label("缩进").click();
    harness.run_steps(2);
    harness.get_by_label("点线制表位 144 pt").click();
    harness.run_steps(5);
    let stops = harness.state().document().paragraph_tab_stops(index);
    assert_eq!(stops.len(), 2);
    assert_eq!(stops[0].position, 72.0);
    assert_eq!(stops[1].position, 144.0);
    assert_eq!(stops[1].leader, WordTabLeader::Dot);
    harness.get_by_label("缩进").click();
    harness.run_steps(2);
    harness.get_by_label("居中制表位 216 pt").click();
    harness.run_steps(5);
    harness.get_by_label("缩进").click();
    harness.run_steps(2);
    harness.get_by_label("右对齐制表位 288 pt").click();
    harness.run_steps(5);
    let stops = harness.state().document().paragraph_tab_stops(index);
    assert_eq!(stops.len(), 4);
    assert_eq!(stops[2].alignment, WordTabAlignment::Center);
    assert_eq!(stops[3].alignment, WordTabAlignment::Right);
    assert_eq!(stops[3].position, 288.0);
    assert!(harness.state().is_dirty());
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
    harness.get_by_label("缩进").click();
    harness.run_steps(2);
    harness.get_by_label("清除制表位").click();
    harness.run_steps(5);
    assert!(harness
        .state()
        .document()
        .paragraph_tab_stops(index)
        .is_empty());
}
