//! Markdown table column alignment.

use danmo_markdown::MarkdownView;
use egui_kittest::Harness;

fn render(source: &'static str) -> Vec<u8> {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([640.0, 320.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(source)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    harness.render().expect("render markdown").as_raw().clone()
}

#[test]
fn table_column_alignment_changes_rendered_layout() {
    let left = render(
        r#"| 名称 | 数值 |
| :--- | :--- |
| Alpha | 12 |
| Beta | 345 |"#,
    );
    let right = render(
        r#"| 名称 | 数值 |
| :--- | ---: |
| Alpha | 12 |
| Beta | 345 |"#,
    );
    let center = render(
        r#"| 名称 | 数值 |
| ---: | :---: |
| Alpha | 12 |
| Beta | 345 |"#,
    );
    assert_ne!(left, right, "right-aligned columns must differ");
    assert_ne!(left, center, "centered columns must differ");
}
