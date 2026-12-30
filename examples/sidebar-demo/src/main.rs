//! Translucent sidebar demo entry point.

use sidebar_demo::{native_options, SidebarDemo};

fn main() -> eframe::Result {
    eframe::run_native(
        "Danmo UI · 半透明侧栏",
        native_options(),
        Box::new(|cc| Ok(Box::new(SidebarDemo::new(cc)))),
    )
}
