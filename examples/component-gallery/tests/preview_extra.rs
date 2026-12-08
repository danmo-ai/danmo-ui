//! Extra gallery section previews.

use egui_kittest::Harness;

fn render_gallery(section: usize, name: &str) {
    let mut app: Option<component_gallery::Gallery> = None;
    let mut harness = Harness::builder()
        .with_size([1240.0, 860.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            let app = app.get_or_insert_with(|| {
                let mut app = component_gallery::Gallery::new_headless(ui.ctx());
                app.set_section(section);
                app
            });
            app.show_ui(ui);
        });
    for _ in 0..6 {
        harness.step();
    }
    let image = harness.render().expect("render gallery");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(&path).expect("save preview");
    println!("wrote {}", path.display());
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_tokens() {
    render_gallery(1, "preview-tokens.png");
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_buttons_and_inputs() {
    render_gallery(2, "preview-buttons.png");
    render_gallery(3, "preview-inputs.png");
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_shell_and_overlays() {
    render_gallery(7, "preview-shell.png");
    render_gallery(8, "preview-overlays.png");
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_layout() {
    render_gallery(6, "preview-layout.png");
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_nord_and_tokyo() {
    for (preset, name) in [
        (danmo_ui::ThemePreset::NordDark, "preview-nord.png"),
        (danmo_ui::ThemePreset::TokyoNight, "preview-tokyo.png"),
    ] {
        let mut app: Option<component_gallery::Gallery> = None;
        let mut harness = Harness::builder()
            .with_size([1240.0, 860.0])
            .with_pixels_per_point(1.0)
            .build_ui(move |ui| {
                let app = app.get_or_insert_with(|| {
                    let mut app = component_gallery::Gallery::new_headless(ui.ctx());
                    app.set_preset(ui.ctx(), preset);
                    app.set_section(1);
                    app
                });
                app.show_ui(ui);
            });
        for _ in 0..6 {
            harness.step();
        }
        let image = harness.render().expect("render gallery");
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        image.save(&path).expect("save preview");
        println!("wrote {}", path.display());
    }
}
