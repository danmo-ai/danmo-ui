//! Manual visual previews. Run with:
//! cargo test -p component-gallery --test preview -- --ignored --nocapture

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
#[ignore = "renders a PNG for manual visual review"]
fn preview_gallery() {
    let mut app: Option<component_gallery::Gallery> = None;
    let mut harness = Harness::builder()
        .with_size([1240.0, 860.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            let app = app.get_or_insert_with(|| component_gallery::Gallery::new_headless(ui.ctx()));
            app.show_ui(ui);
        });
    for _ in 0..4 {
        harness.run();
    }
    let image = harness.render().expect("render gallery");
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/preview-gallery.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(&path).expect("save preview-gallery.png");
    println!("wrote {}", path.display());

    harness.get_by_label("切换到浅色").click();
    for _ in 0..3 {
        harness.step();
    }
    let image = harness.render().expect("render light gallery");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/preview-gallery-light.png");
    image.save(&path).expect("save preview-gallery-light.png");
    println!("wrote {}", path.display());

    harness.get_by_label("应用外壳").click();
    for _ in 0..4 {
        harness.step();
    }
    let image = harness.render().expect("render chrome gallery");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/preview-gallery-chrome.png");
    image.save(&path).expect("save preview-gallery-chrome.png");
    println!("wrote {}", path.display());

    harness.get_by_label("导航").click();
    for _ in 0..4 {
        harness.step();
    }
    let image = harness.render().expect("render navigation gallery");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/preview-gallery-navigation.png");
    image
        .save(&path)
        .expect("save preview-gallery-navigation.png");
    println!("wrote {}", path.display());

    harness.get_by_label("工作流").click();
    for _ in 0..4 {
        harness.step();
    }
    let image = harness.render().expect("render workflow gallery");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/preview-gallery-workflow.png");
    image
        .save(&path)
        .expect("save preview-gallery-workflow.png");
    println!("wrote {}", path.display());
}
