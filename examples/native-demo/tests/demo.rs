//! Interaction and contrast checks for the translucent sidebar demo.

use danmo_ui_core::ThemeMode;
use egui::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use native_demo::{NativeDemo, Page, Wallpaper};

fn harness(size: [f32; 2]) -> Harness<'static, Option<NativeDemo>> {
    let mut harness = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut Option<NativeDemo>| {
                app.get_or_insert_with(|| {
                    let mut demo = NativeDemo::new_headless(ui.ctx());
                    demo.demo.open(Page::Material);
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

fn demo<'a>(harness: &'a mut Harness<'static, Option<NativeDemo>>) -> &'a mut NativeDemo {
    harness.state_mut().as_mut().unwrap()
}

#[test]
fn rows_and_search_navigate() {
    let mut h = harness([1200.0, 780.0]);
    h.get_by_role_and_label(Role::ListItem, "输入").click();
    h.run();
    assert!(h.query_all_by_label("输入").count() > 1);

    h.get_by_label("搜索侧栏").focus();
    h.run();
    h.get_by_label("搜索侧栏").type_text("runtime");
    h.run();
    assert!(h.query_by_role_and_label(Role::ListItem, "按钮").is_none());
    h.get_by_role_and_label(Role::ListItem, "runtime.rs");
}

#[test]
fn tuned_ink_keeps_contrast_on_every_wallpaper() {
    let mut h = harness([1200.0, 780.0]);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        let ctx = h.ctx.clone();
        demo(&mut h).demo.set_mode(&ctx, mode);
        for (wallpaper, _) in Wallpaper::ALL {
            demo(&mut h).demo.set_wallpaper(wallpaper);
            h.run();
            let ratio = demo(&mut h).demo.worst_contrast().unwrap();
            assert!(ratio >= 4.5, "{mode:?} {wallpaper:?}: {ratio}");
        }
    }

    demo(&mut h).demo.set_wallpaper(Wallpaper::White);
    demo(&mut h).demo.set_tuned_ink(false);
    h.run();
    assert!(demo(&mut h).demo.worst_contrast().unwrap() < 4.5);

    h.get_by_role_and_label(Role::Switch, "降低透明度").click();
    h.run();
    assert!(demo(&mut h).demo.worst_contrast().unwrap() >= 4.5);
}

#[test]
fn narrow_window_moves_the_sidebar_into_a_drawer() {
    let mut h = harness([640.0, 600.0]);
    assert!(h.query_by_role_and_label(Role::ListItem, "按钮").is_none());
    h.get_by_label("切换导航").click();
    h.run_steps(5);
    h.get_by_role_and_label(Role::ListItem, "按钮").click();
    h.run_steps(5);
    assert!(h.query_by_role_and_label(Role::ListItem, "按钮").is_none());
    assert!(h.query_all_by_label("按钮").count() > 0);
}

#[test]
fn sidebar_switches_between_gallery_and_documents() {
    let mut h = harness([1360.0, 1200.0]);
    h.get_by_role_and_label(Role::ListItem, "runtime.rs")
        .click();
    h.run_steps(3);
    assert_eq!(demo(&mut h).demo.page(), Page::Extra(1));
    h.get_by_label("切换检查器");
    h.get_by_role_and_label(Role::ListItem, "概览").click();
    h.run_steps(3);
    assert_eq!(demo(&mut h).demo.page(), Page::Gallery(0));
    assert!(h.query_by_label("切换检查器").is_none());
}

#[test]
fn deep_links_accept_old_slugs() {
    assert_eq!(Page::from_slug("themes"), Some(Page::Gallery(1)));
    assert_eq!(Page::from_slug("feedback"), Some(Page::Gallery(8)));
    assert_eq!(Page::from_slug("material"), Some(Page::Material));
    for i in 0..10 {
        assert_eq!(
            Page::from_slug(Page::Gallery(i).slug()),
            Some(Page::Gallery(i))
        );
    }
}
