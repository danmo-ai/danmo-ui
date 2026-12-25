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
        .with_size([1280.0, 700.0])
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

#[test]
fn compact_toolbar_opens_and_closes_search() {
    let mut installed = false;
    let view = WordView::from_bytes(SAMPLE.to_vec()).expect("word");
    let mut harness = Harness::builder().with_size([480.0, 700.0]).build_ui_state(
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
    assert!(harness.query_by_label("搜索 Word…").is_none());
    assert!(harness.query_by_label("复制全文").is_some());
    assert!(harness.query_by_label("批注与修订").is_some());

    harness.get_by_label("搜索 Word").click_accesskit();
    harness.run_steps(2);
    assert!(harness.state().search_open());
    harness
        .get_by_role_and_label(Role::TextInput, "搜索 Word…")
        .type_text("e");
    harness.run_steps(3);
    assert!(harness.state().search_hits() > 0);

    harness.get_by_label("搜索 Word").click_accesskit();
    harness.run_steps(2);
    assert_eq!(harness.state().search_hits(), 0);
    assert!(harness.query_by_label("搜索 Word…").is_none());
}
