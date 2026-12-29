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
    render_gallery(5, "preview-data.png");
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_system_blue_appearances() {
    for (light, name) in [
        (false, "preview-system-blue.png"),
        (true, "preview-system-blue-light.png"),
    ] {
        let mut app: Option<component_gallery::Gallery> = None;
        let mut harness = Harness::builder()
            .with_size([1240.0, 860.0])
            .with_pixels_per_point(1.0)
            .build_ui(move |ui| {
                let app = app.get_or_insert_with(|| {
                    let mut app = component_gallery::Gallery::new_headless(ui.ctx());
                    app.set_theme(ui.ctx(), "system-blue");
                    if light {
                        app.set_mode(ui.ctx(), danmo_ui::ThemeMode::Light);
                    }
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

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_controls() {
    use std::cell::RefCell;

    use danmo_ui::{install, ColorPicker, DateTimeField, RangeSlider, RangeValue};
    use egui_kittest::kittest::Queryable;

    let state = RefCell::new((
        RangeValue::new(20.0, 80.0),
        egui::Color32::from_rgb(0x0a, 0x84, 0xff),
        String::from("2026-12-08 09:30"),
    ));
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([520.0, 460.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            if !installed {
                install(ui.ctx());
                installed = true;
            }
            let mut state = state.borrow_mut();
            ui.add_space(12.0);
            RangeSlider::new(&mut state.0)
                .range(0.0, 100.0)
                .step(5.0)
                .label("预算范围")
                .show(ui);
            ui.add_space(14.0);
            ColorPicker::new("preview-accent", &mut state.1)
                .label("强调色")
                .swatches(&[
                    egui::Color32::from_rgb(0x0a, 0x84, 0xff),
                    egui::Color32::from_rgb(0xa9, 0x6b, 0xff),
                    egui::Color32::from_rgb(0x32, 0xd7, 0x4b),
                    egui::Color32::from_rgb(0xff, 0x9f, 0x0a),
                    egui::Color32::from_rgb(0xff, 0x45, 0x3a),
                ])
                .show(ui);
            ui.add_space(14.0);
            DateTimeField::new("preview-date", &mut state.2)
                .label("开始时间")
                .with_time(true)
                .show(ui);
        });
    harness.run();
    harness.get_by_label("选择日期").click();
    harness.run();
    let image = harness.render().expect("render controls");
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/preview-controls.png");
    image.save(&path).expect("save preview");
    println!("wrote {}", path.display());
}

#[test]
#[ignore = "renders PNG previews for manual visual review"]
fn preview_default_light() {
    let mut app: Option<component_gallery::Gallery> = None;
    let mut harness = Harness::builder()
        .with_size([1240.0, 860.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            let app = app.get_or_insert_with(|| {
                let mut app = component_gallery::Gallery::new_headless(ui.ctx());
                app.set_mode(ui.ctx(), danmo_ui::ThemeMode::Light);
                app.set_section(0);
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
        .join("preview-light.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(&path).expect("save preview");
    println!("wrote {}", path.display());
}
