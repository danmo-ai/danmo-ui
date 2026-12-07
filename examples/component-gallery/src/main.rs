//! Component gallery entry point.

use component_gallery::Gallery;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 860.0])
            .with_min_inner_size([980.0, 640.0])
            .with_title("Danmo UI · 组件画廊"),
        ..Default::default()
    };
    eframe::run_native(
        "Danmo UI · 组件画廊",
        options,
        Box::new(|cc| Ok(Box::new(Gallery::new(cc)))),
    )
}
