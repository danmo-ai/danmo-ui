//! Markdown math renders readable Unicode instead of raw TeX source.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"行内 $E = mc^2$ 公式

$$
\frac{a}{b} + \sqrt{x^2 + y^2} \leq \infty
$$
"#;

#[test]
fn inline_and_block_math_render_unicode() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 420.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(4);
    assert!(harness
        .query_all_by_label_contains("E = mc²")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("a/b + √(x² + y²) ≤ ∞")
        .next()
        .is_some());
    assert!(harness
        .query_all_by_label_contains("\\frac")
        .next()
        .is_none());
}
