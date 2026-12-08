//! PNG kit-diff regression. Renders gallery sections and compares them with
//! checked-in snapshots. Manual only because it needs a GPU adapter.
//!
//! Refresh with `UPDATE_KIT_SNAPSHOTS=1 cargo test -p component-gallery --test kit_diff -- --ignored`.

use std::path::PathBuf;

use egui_kittest::Harness;

const SECTIONS: [(usize, &str); 4] = [
    (0, "overview"),
    (3, "inputs"),
    (6, "layout"),
    (10, "workflow"),
];

const PIXEL_TOLERANCE: u8 = 8;
const MAX_DIFF_RATIO: f32 = 0.002;

fn harness_for(section: usize) -> Harness<'static, ()> {
    let mut app: Option<component_gallery::Gallery> = None;
    Harness::builder()
        .with_size([1240.0, 860.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            let app = app.get_or_insert_with(|| {
                let mut gallery = component_gallery::Gallery::new_headless(ui.ctx());
                danmo_ui_egui::set_reduce_motion(ui.ctx(), true);
                gallery.set_section(section);
                gallery
            });
            app.show_ui(ui);
        })
}

fn snapshot_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/kit")
}

fn diff_ratio(a: &image::RgbaImage, b: &image::RgbaImage) -> f32 {
    let (width, height) = a.dimensions();
    if (width, height) != b.dimensions() {
        return 1.0;
    }
    let mut changed = 0usize;
    for (x, y, pixel) in a.enumerate_pixels() {
        let other = b.get_pixel(x, y);
        if pixel
            .0
            .iter()
            .zip(other.0.iter())
            .any(|(left, right)| left.abs_diff(*right) > PIXEL_TOLERANCE)
        {
            changed += 1;
        }
    }
    changed as f32 / (width * height) as f32
}

#[test]
#[ignore = "renders PNGs and diffs against checked-in kit snapshots"]
fn kit_diff() {
    let update = std::env::var("UPDATE_KIT_SNAPSHOTS").is_ok();
    let dir = snapshot_dir();
    std::fs::create_dir_all(&dir).expect("create snapshot dir");

    let mut failures = Vec::new();
    for (section, name) in SECTIONS {
        let mut harness = harness_for(section);
        harness.run_steps(8);
        let actual = harness.render().expect("render section");
        let path = dir.join(format!("{name}.png"));
        if update || !path.exists() {
            actual.save(&path).expect("save snapshot");
            continue;
        }
        let expected = image::open(&path).expect("open snapshot").to_rgba8();
        let ratio = diff_ratio(&actual, &expected);
        if ratio > MAX_DIFF_RATIO {
            failures.push(format!(
                "{name}: {:.3}% pixels differ (limit {:.1}%)",
                ratio * 100.0,
                MAX_DIFF_RATIO * 100.0
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "kit-diff mismatches:\n{}\nRun with UPDATE_KIT_SNAPSHOTS=1 to refresh.",
        failures.join("\n")
    );
}
