//! Manual visual previews. Run with:
//! cargo test -p native-demo --test preview -- --ignored --nocapture

use danmo_ui_core::ThemeMode;
use egui_kittest::Harness;
use native_demo::{NativeDemo, Page, Wallpaper};

#[test]
#[ignore = "renders PNGs for manual visual review"]
fn preview_sidebar() {
    let cases = [
        (
            "light",
            ThemeMode::Light,
            Wallpaper::Dusk,
            [1360.0, 880.0],
            Page::Gallery(0),
        ),
        (
            "dark",
            ThemeMode::Dark,
            Wallpaper::Lagoon,
            [1360.0, 880.0],
            Page::Material,
        ),
        (
            "docs",
            ThemeMode::Light,
            Wallpaper::Meadow,
            [1360.0, 880.0],
            Page::Extra(0),
        ),
        (
            "narrow",
            ThemeMode::Light,
            Wallpaper::Meadow,
            [640.0, 600.0],
            Page::Gallery(0),
        ),
    ];
    for (name, mode, wallpaper, size, page) in cases {
        let mut app: Option<NativeDemo> = None;
        let mut harness = Harness::builder()
            .with_size(size)
            .with_pixels_per_point(1.0)
            .build_ui(move |ui| {
                app.get_or_insert_with(|| {
                    let mut demo = NativeDemo::new_headless(ui.ctx());
                    demo.set_mode(ui.ctx(), mode);
                    demo.demo.set_wallpaper(wallpaper);
                    demo.demo.open(page);
                    demo
                })
                .show_ui(ui);
            });
        harness.run();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../target/preview-demo-{name}.png"));
        harness.render().expect("render").save(&path).expect("save");
        println!("wrote {}", path.display());
    }
}
