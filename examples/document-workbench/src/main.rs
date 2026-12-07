//! Document workbench entry point.

use document_workbench::Workbench;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 860.0])
            .with_min_inner_size([1040.0, 660.0])
            .with_title("Danmo Workbench · 文档 Surface"),
        ..Default::default()
    };
    eframe::run_native(
        "Danmo Workbench · 文档 Surface",
        options,
        Box::new(|cc| Ok(Box::new(Workbench::new(cc)))),
    )
}
