//! Sheet grid renders cached cell styles.

use betteroffice_xlsx::StylePatch;
use danmo_sheet::{SheetView, Workbook};
use egui_kittest::Harness;

const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.xlsx");

fn render(view: SheetView) -> Vec<u8> {
    let mut installed = false;
    let mut harness = Harness::builder().with_size([960.0, 620.0]).build_ui_state(
        move |ui, view: &mut SheetView| {
            if !installed {
                danmo_ui_egui::install(ui.ctx());
                installed = true;
            }
            view.show(ui);
        },
        view,
    );
    harness.run_steps(4);
    harness.render().expect("render sheet").as_raw().clone()
}

#[test]
fn styled_cells_paint_their_formatting() {
    let plain = SheetView::new(Workbook::from_bytes(SAMPLE.to_vec()).expect("plain"));
    let plain_image = render(plain);

    let mut workbook = Workbook::from_bytes(SAMPLE.to_vec()).expect("styled");
    workbook
        .patch_style(
            0,
            2,
            0,
            StylePatch {
                bold: Some(true),
                italic: Some(true),
                font_size: Some(18.0),
                text_color: Some("#ff0000".to_owned()),
                fill_color: Some("#00ff00".to_owned()),
                horizontal_alignment: Some(betteroffice_xlsx::HorizontalAlignment::Center),
                ..Default::default()
            },
        )
        .expect("style");
    let styled = SheetView::new(workbook);
    let styled_image = render(styled);
    assert_ne!(
        plain_image, styled_image,
        "grid must paint cached cell styles"
    );
}
