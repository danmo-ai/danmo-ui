//! Word in-document search.

use danmo_word::WordView;
use egui::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn word_search_counts_and_navigates_hits() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let mut harness = Harness::builder()
        .with_size([1080.0, 700.0])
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
    let field = harness
        .get_all_by_role(Role::TextInput)
        .next()
        .expect("word search input");
    field.click();
    harness.run_steps(2);
    harness.get_by_role(Role::TextInput).type_text("e");
    harness.run_steps(3);
    let hits = harness.state().search_hits();
    assert!(
        hits > 1,
        "sample word document should have several hits: {hits}"
    );
    assert_eq!(harness.state().search_index(), 0);
    harness.get_by_label("下一个命中").click();
    harness.run_steps(3);
    assert_eq!(harness.state().search_index(), 1);
    harness.get_by_label("上一个命中").click();
    harness.run_steps(3);
    assert_eq!(harness.state().search_index(), 0);
    assert!(harness.state().selected_paragraph().is_some());
}
