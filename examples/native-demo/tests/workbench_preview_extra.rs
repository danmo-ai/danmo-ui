//! Extra visual previews for the code and diff surfaces.

use egui_kittest::Harness;

fn render_workbench(doc_index: usize, name: &str) {
    render_workbench_at(doc_index, name, 1280.0, None);
}

fn render_workbench_at(
    doc_index: usize,
    name: &str,
    width: f32,
    mode: Option<danmo_ui::ThemeMode>,
) {
    let mut app: Option<native_demo::NativeDemo> = None;
    let mut harness = Harness::builder()
        .with_size([width, 860.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            let app = app.get_or_insert_with(|| {
                let mut app = native_demo::NativeDemo::documents_headless(ui.ctx());
                if let Some(mode) = mode {
                    app.set_mode(ui.ctx(), mode);
                }
                app.open_doc(doc_index);
                app
            });
            app.show_ui(ui);
        });
    for _ in 0..4 {
        harness.run();
    }
    let image = harness.render().expect("render workbench");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(&path).expect("save preview");
    println!("wrote {}", path.display());
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_code() {
    render_workbench(1, "preview-code.png");
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_pdf() {
    render_workbench(3, "preview-pdf.png");
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_word() {
    render_workbench(4, "preview-word.png");
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_sheet() {
    render_workbench(5, "preview-sheet.png");
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_slides() {
    render_workbench(6, "preview-slides.png");
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_office_light_and_narrow() {
    for (doc, name) in [
        (4, "preview-word-light.png"),
        (5, "preview-sheet-light.png"),
        (6, "preview-slides-light.png"),
    ] {
        render_workbench_at(doc, name, 1280.0, Some(danmo_ui::ThemeMode::Light));
    }
    render_workbench_at(4, "preview-word-narrow.png", 1040.0, None);
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_webview() {
    render_workbench(7, "preview-webview.png");
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_diff() {
    use egui_kittest::kittest::Queryable;

    let mut app: Option<native_demo::NativeDemo> = None;
    let mut harness = Harness::builder()
        .with_size([1280.0, 860.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            let app = app.get_or_insert_with(|| {
                let mut app = native_demo::NativeDemo::documents_headless(ui.ctx());
                app.open_doc(2);
                app
            });
            app.show_ui(ui);
        });
    for _ in 0..4 {
        harness.step();
    }
    harness.get_by_label("分栏").click();
    for _ in 0..4 {
        harness.step();
    }
    let image = harness.render().expect("render split diff");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/preview-split-diff.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(&path).expect("save preview");
    println!("wrote {}", path.display());
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_pdf_selection_and_search() {
    let mut app: Option<native_demo::NativeDemo> = None;
    let mut harness = Harness::builder()
        .with_size([1280.0, 860.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            let app = app.get_or_insert_with(|| {
                let mut app = native_demo::NativeDemo::documents_headless(ui.ctx());
                app.open_doc(3);
                app.documents_mut().pdf_search("DANMO-UI-PDF-SEARCH-TOKEN");
                app.documents_mut().pdf_select(0, 0, 18);
                app
            });
            app.show_ui(ui);
        });
    for _ in 0..4 {
        harness.step();
    }
    let image = harness.render().expect("render pdf selection");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/preview-pdf-selection.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(&path).expect("save preview");
    println!("wrote {}", path.display());
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_markdown_fences() {
    use danmo_ui::markdown::MarkdownView;

    const SOURCE: &str = r#"# 图表与变更

```mermaid
flowchart LR
  A[Markdown] --> B[Native Render]
  B --> C[Selection]
```

```diff
@@ -1,3 +1,4 @@
 pub struct DocumentMeta {
-    pub kind: DocumentKind,
+    pub kind: DocumentKind,
+    pub title: String,
 }
```
"#;

    let mut view: Option<MarkdownView> = None;
    let mut harness = Harness::builder()
        .with_size([900.0, 720.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            let view = view.get_or_insert_with(|| {
                danmo_ui::install(ui.ctx());
                MarkdownView::new(SOURCE)
            });
            view.show(ui);
        });
    for _ in 0..4 {
        harness.run();
    }
    let image = harness.render().expect("render markdown fences");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/preview-markdown-fences.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(&path).expect("save preview");
    println!("wrote {}", path.display());
}
