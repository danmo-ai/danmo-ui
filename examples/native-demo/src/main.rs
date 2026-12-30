//! Native demo entry point.

use native_demo::{native_options, NativeDemo};

fn main() -> eframe::Result {
    eframe::run_native(
        "Danmo UI",
        native_options(),
        Box::new(|cc| Ok(Box::new(NativeDemo::new(cc)))),
    )
}
