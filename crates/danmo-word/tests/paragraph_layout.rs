//! Word paragraph indentation presets and pagination controls through the ribbon.

use danmo_word::{WordParagraphIndent, WordView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.docx");

#[test]
fn ribbon_sets_indent_presets_and_pagination_flags() {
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
    harness.get_by_label("首行缩进 24 pt").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().paragraph_indent(index),
        WordParagraphIndent {
            left: 0.0,
            right: 0.0,
            first_line: 24.0,
        }
    );
    harness.get_by_label("缩进").click();
    harness.run_steps(2);
    harness.get_by_label("悬挂缩进 24 pt").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().paragraph_indent(index),
        WordParagraphIndent {
            left: 24.0,
            right: 0.0,
            first_line: -24.0,
        }
    );
    harness.get_by_label("缩进").click();
    harness.run_steps(2);
    harness.get_by_label("右缩进 24 pt").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().paragraph_indent(index),
        WordParagraphIndent {
            left: 24.0,
            right: 24.0,
            first_line: -24.0,
        }
    );
    harness.get_by_label("缩进").click();
    harness.run_steps(2);
    harness.get_by_label("清除段落缩进").click();
    harness.run_steps(5);
    assert_eq!(
        harness.state().document().paragraph_indent(index),
        WordParagraphIndent::default()
    );
    harness.get_by_label("段间距").click();
    harness.run_steps(2);
    harness.get_by_label("与下段同页").click();
    harness.run_steps(5);
    assert!(harness.state().document().paragraph_keep_with_next(index));
    harness.get_by_label("段间距").click();
    harness.run_steps(2);
    harness.get_by_label("段中不分页").click();
    harness.run_steps(5);
    assert!(harness
        .state()
        .document()
        .paragraph_keep_lines_together(index));
    harness.get_by_label("段间距").click();
    harness.run_steps(2);
    harness.get_by_label("取消孤行控制").click();
    harness.run_steps(5);
    assert!(!harness.state().document().paragraph_widow_control(index));
    harness.get_by_label("段间距").click();
    harness.run_steps(2);
    harness.get_by_label("启用孤行控制").click();
    harness.run_steps(5);
    assert!(harness.state().document().paragraph_widow_control(index));
    assert!(harness.state().is_dirty());
    assert!(harness.state().document().render_page(0, 0.5).is_ok());
}
