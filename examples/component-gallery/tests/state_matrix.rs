//! Light/dark interaction-state previews for visual review.

use danmo_ui_egui::{Button, Checkbox, IconButton, Segmented, Select, Slider, Switch, TextInput};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[derive(Default)]
struct State {
    checked: bool,
    switched: bool,
    slider: f32,
    choice: usize,
    text: String,
}

fn render(mode: danmo_ui_core::ThemeMode, name: &str) {
    let options = [(0usize, "日"), (1usize, "周"), (2usize, "月")];
    let mut installed = false;
    let mut harness = Harness::builder()
        .with_size([900.0, 720.0])
        .with_pixels_per_point(1.0)
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, state: &mut State| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    danmo_ui_egui::apply_theme(
                        ui.ctx(),
                        &danmo_ui_core::Theme::named("system-blue", mode),
                    );
                    installed = true;
                }
                if state.text.is_empty() {
                    state.text = "danmo-ui".to_owned();
                }
                ui.painter().rect_filled(
                    ui.max_rect(),
                    egui::CornerRadius::ZERO,
                    danmo_ui_egui::theme(ui.ctx()).palette.bg_page,
                );
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(16.0);
                    ui.heading(if mode.is_dark() {
                        "macOS 暗色状态"
                    } else {
                        "macOS 亮色状态"
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        Button::primary("键盘焦点按钮").show(ui);
                        Button::new("悬停按钮").show(ui);
                        Button::new("选中按钮").selected(true).show(ui);
                        Button::new("加载按钮").loading(true).show(ui);
                        Button::new("禁用按钮").enabled(false).show(ui);
                        Button::danger("危险按钮").show(ui);
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        IconButton::new(danmo_ui_core::Icon::Search, "搜索").show(ui);
                        IconButton::new(danmo_ui_core::Icon::Check, "选中图标")
                            .selected(true)
                            .show(ui);
                        IconButton::new(danmo_ui_core::Icon::Refresh, "加载图标")
                            .loading(true)
                            .show(ui);
                        IconButton::new(danmo_ui_core::Icon::Close, "禁用图标")
                            .enabled(false)
                            .show(ui);
                    });
                    ui.add_space(16.0);
                    TextInput::new(&mut state.text)
                        .label("项目名称")
                        .hint("中文与 English 混排")
                        .show(ui);
                    TextInput::new(&mut state.text)
                        .label("错误与焦点")
                        .error("无法解析主机名，请检查网络")
                        .show(ui);
                    TextInput::new(&mut state.text)
                        .label("禁用输入")
                        .enabled(false)
                        .show(ui);
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        Checkbox::new(&mut state.checked, "启用同步").show(ui);
                        Switch::new(&mut state.switched, "自动更新").show(ui);
                    });
                    ui.add_space(8.0);
                    Select::new("state-select", &mut state.choice, &options)
                        .label("时间范围")
                        .show(ui);
                    Segmented::new("state-segmented", &mut state.choice, &options).show(ui);
                    Slider::new(&mut state.slider)
                        .range(0.0, 100.0)
                        .label("采样温度")
                        .show(ui);
                });
            },
            State::default(),
        );
    harness.run_steps(3);
    harness.get_by_label("悬停按钮").hover();
    harness.key_press(egui::Key::Tab);
    harness.run_steps(20);
    let image = harness.render().expect("render state matrix");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(name);
    image.save(path).expect("save state matrix");
}

#[test]
#[ignore = "renders GPU previews for manual visual review"]
fn preview_system_blue_state_matrix() {
    render(danmo_ui_core::ThemeMode::Light, "preview-state-light.png");
    render(danmo_ui_core::ThemeMode::Dark, "preview-state-dark.png");
}
