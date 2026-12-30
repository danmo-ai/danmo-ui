//! Interaction and contrast checks for the translucent sidebar demo.

use danmo_ui_core::ThemeMode;
use egui::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use sidebar_demo::{SidebarDemo, Wallpaper};

fn harness(size: [f32; 2]) -> Harness<'static, Option<SidebarDemo>> {
    let mut harness = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut Option<SidebarDemo>| {
                app.get_or_insert_with(|| {
                    let demo = SidebarDemo::new_headless(ui.ctx());
                    danmo_ui_egui::set_reduce_motion(ui.ctx(), true);
                    demo
                })
                .show_ui(ui);
            },
            None,
        );
    harness.run();
    harness
}

fn demo<'a>(harness: &'a mut Harness<'static, Option<SidebarDemo>>) -> &'a mut SidebarDemo {
    harness.state_mut().as_mut().unwrap()
}

#[test]
fn rows_and_search_navigate() {
    let mut h = harness([1200.0, 780.0]);
    h.get_by_role_and_label(Role::ListItem, "图片").click();
    h.run();
    assert!(h.query_all_by_label("图片").count() > 1);

    h.get_by_label("搜索侧栏").focus();
    h.run();
    h.get_by_label("搜索侧栏").type_text("代码");
    h.run();
    assert!(h.query_by_role_and_label(Role::ListItem, "下载").is_none());
    h.get_by_role_and_label(Role::ListItem, "示例代码");
}

#[test]
fn tuned_ink_keeps_contrast_on_every_wallpaper() {
    let mut h = harness([1200.0, 780.0]);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        let ctx = h.ctx.clone();
        demo(&mut h).set_mode(&ctx, mode);
        for (wallpaper, _) in Wallpaper::ALL {
            demo(&mut h).set_wallpaper(wallpaper);
            h.run();
            let ratio = demo(&mut h).worst_contrast().unwrap();
            assert!(ratio >= 4.5, "{mode:?} {wallpaper:?}: {ratio}");
        }
    }

    demo(&mut h).set_wallpaper(Wallpaper::White);
    demo(&mut h).set_tuned_ink(false);
    h.run();
    assert!(demo(&mut h).worst_contrast().unwrap() < 4.5);

    h.get_by_role_and_label(Role::Switch, "降低透明度").click();
    h.run();
    assert!(demo(&mut h).worst_contrast().unwrap() >= 4.5);
}

#[test]
fn narrow_window_moves_the_sidebar_into_a_drawer() {
    let mut h = harness([640.0, 600.0]);
    assert!(h.query_by_role_and_label(Role::ListItem, "下载").is_none());
    h.get_by_label("切换侧栏").click();
    h.run_steps(5);
    h.get_by_role_and_label(Role::ListItem, "下载").click();
    h.run_steps(5);
    assert!(h.query_by_role_and_label(Role::ListItem, "下载").is_none());
    assert!(h.query_all_by_label("下载").count() > 0);
}
