use danmo_ui_egui::TextInput;
use egui_kittest::Harness;

#[test]
fn text_input_is_named_for_accessibility() {
    let mut installed = false;
    let mut harness = Harness::builder().build_ui(move |ui| {
        if !installed {
            danmo_ui_egui::install(ui.ctx());
            installed = true;
        }
        let mut value = String::new();
        TextInput::new(&mut value).label("项目名称").show(ui);
    });
    harness.run();
    let unnamed = harness.unnamed_widgets();
    assert!(unnamed.is_empty(), "unnamed widgets: {unnamed:?}");
}
