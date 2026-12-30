//! Manual visual previews. Run with:
//! cargo test -p sidebar-demo --test preview -- --ignored --nocapture

use danmo_ui_core::ThemeMode;
use egui_kittest::Harness;
use sidebar_demo::{SidebarDemo, Wallpaper};

#[test]
#[ignore = "renders PNGs for manual visual review"]
fn preview_sidebar() {
    let cases = [
        ("light", ThemeMode::Light, Wallpaper::Dusk, [1200.0, 780.0]),
        ("dark", ThemeMode::Dark, Wallpaper::Lagoon, [1200.0, 780.0]),
        (
            "stripes",
            ThemeMode::Light,
            Wallpaper::Stripes,
            [1200.0, 780.0],
        ),
        (
            "narrow",
            ThemeMode::Light,
            Wallpaper::Meadow,
            [600.0, 600.0],
        ),
    ];
    for (name, mode, wallpaper, size) in cases {
        let mut app: Option<SidebarDemo> = None;
        let mut harness = Harness::builder()
            .with_size(size)
            .with_pixels_per_point(1.0)
            .build_ui(move |ui| {
                app.get_or_insert_with(|| {
                    let mut demo = SidebarDemo::new_headless(ui.ctx());
                    demo.set_mode(ui.ctx(), mode);
                    demo.set_wallpaper(wallpaper);
                    demo
                })
                .show_ui(ui);
            });
        harness.run();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../target/preview-sidebar-{name}.png"));
        harness.render().expect("render").save(&path).expect("save");
        println!("wrote {}", path.display());
    }
}
