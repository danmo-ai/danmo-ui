//! Safe inline and block HTML rendering in Markdown.

use danmo_markdown::MarkdownView;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const SOURCE: &str = r#"正文 <b>粗体</b>、<u>下划线</u>、<mark>高亮</mark> 与 <a href="https://example.com">链接</a>。

<div>HTML 块内容 &amp; 实体</div>

<script>alert(1)</script>

<style>.secret { color: red; }</style>

<p>段落 <code>inline</code> 与 <strong>strong</strong><br>换行</p>
"#;

#[test]
fn renders_safe_inline_and_block_html_and_drops_scripts() {
    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([720.0, 520.0])
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui_egui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    harness.run_steps(5);
    for expected in [
        "粗体",
        "下划线",
        "高亮",
        "链接",
        "HTML 块内容",
        "实体",
        "inline",
        "strong",
        "换行",
    ] {
        assert!(
            harness
                .query_all_by_label_contains(expected)
                .next()
                .is_some(),
            "missing rendered text: {expected}"
        );
    }
    for hidden in ["alert(1)", ".secret", "<b>", "</b>", "<script>"] {
        assert!(
            harness.query_all_by_label_contains(hidden).next().is_none(),
            "unexpected raw or script content: {hidden}"
        );
    }
}
