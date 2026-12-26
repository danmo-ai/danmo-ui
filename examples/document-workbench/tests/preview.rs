//! Manual visual preview. Run with:
//! cargo test -p document-workbench --test preview -- --ignored --nocapture

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
#[ignore = "renders a PNG for manual visual review"]
fn preview_workbench() {
    let mut app: Option<document_workbench::Workbench> = None;
    let mut harness = Harness::builder()
        .with_size([1280.0, 860.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            let app =
                app.get_or_insert_with(|| document_workbench::Workbench::new_headless(ui.ctx()));
            app.show_ui(ui);
        });
    for _ in 0..4 {
        harness.run();
    }
    let image = harness.render().expect("render workbench");
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/preview-workbench.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(&path).expect("save preview-workbench.png");
    println!("wrote {}", path.display());

    harness.get_by_label("切换检查器").click();
    for _ in 0..8 {
        harness.step();
    }
    let image = harness.render().expect("render workbench inspector");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/preview-workbench-inspector.png");
    image
        .save(&path)
        .expect("save preview-workbench-inspector.png");
    println!("wrote {}", path.display());
}
