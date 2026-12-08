//! Manual visual preview of the workflow shell.

use egui_kittest::Harness;

#[test]
#[ignore = "renders a PNG for manual visual review"]
fn preview_workflow_shell() {
    let mut app: Option<workflow_shell::WorkflowShell> = None;
    let mut harness = Harness::builder()
        .with_size([1280.0, 860.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            let shell =
                app.get_or_insert_with(|| workflow_shell::WorkflowShell::new_headless(ui.ctx()));
            shell.show_ui(ui);
        });
    for _ in 0..6 {
        harness.step();
    }
    let image = harness.render().expect("render workflow shell");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/preview-workflow-shell.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(&path).expect("save preview");
    println!("wrote {}", path.display());
}
