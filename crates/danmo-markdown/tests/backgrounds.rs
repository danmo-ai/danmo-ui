//! Inline code chips stay continuous, and tables do not paint zebra blocks.

use danmo_markdown::MarkdownView;
use danmo_ui_core::Theme;
use egui_kittest::Harness;
use image::RgbaImage;

fn render(source: &'static str) -> RgbaImage {
    let mut view: Option<MarkdownView> = None;
    let mut initialized = false;
    let mut harness = Harness::builder()
        .with_size([720.0, 360.0])
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            if !initialized {
                danmo_ui_egui::install(ui.ctx());
                initialized = true;
            }
            let theme = Theme::light();
            danmo_ui_egui::apply_theme(ui.ctx(), &theme);
            ui.painter()
                .rect_filled(ui.max_rect(), 0.0, theme.palette.bg_page);
            let view = view.get_or_insert_with(|| MarkdownView::new(source));
            view.show(ui);
        });
    harness.run_steps(4);
    harness.render().expect("render markdown")
}

fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 3] {
    let p = image.get_pixel(x, y).0;
    [p[0], p[1], p[2]]
}

fn near(a: [u8; 3], b: [u8; 3], tol: u8) -> bool {
    a[0].abs_diff(b[0]) <= tol && a[1].abs_diff(b[1]) <= tol && a[2].abs_diff(b[2]) <= tol
}

#[test]
fn cjk_inline_code_paints_one_chip() {
    let image = render("前文 `原生界面` 后文");
    let theme = Theme::light();
    let code = theme.palette.code_bg;
    let code_rgb = [code.r(), code.g(), code.b()];
    let (width, height) = image.dimensions();

    let mut chip_rows = Vec::new();
    for y in 0..height {
        let mut runs = 0;
        let mut in_run = false;
        for x in 0..width {
            let hit = near(pixel(&image, x, y), code_rgb, 2);
            if hit && !in_run {
                runs += 1;
                in_run = true;
            } else if !hit {
                in_run = false;
            }
        }
        if runs > 0 {
            chip_rows.push((y, runs));
        }
    }

    assert!(
        chip_rows.len() >= 4,
        "inline code should paint a code_bg chip, rows={chip_rows:?}"
    );
    let edge_runs = [chip_rows[0].1, chip_rows[chip_rows.len() - 1].1];
    assert_eq!(
        edge_runs,
        [1, 1],
        "CJK inline code must stay one chip on the padded edges, got {chip_rows:?}"
    );
}

#[test]
fn markdown_table_rows_are_not_zebra_blocks() {
    let image = render(
        "| 层 | 负责 |\n| --- | --- |\n| danmo-ui | Token |\n| danmo-work | 界面 |\n| danmo-agent | Loop |\n",
    );
    let theme = Theme::light();
    let page = theme.palette.bg_page;
    let page_rgb = [page.r(), page.g(), page.b()];
    let stripe = theme.palette.flattened_bg(theme.palette.row_alternate);
    let stripe_rgb = [stripe.r(), stripe.g(), stripe.b()];
    let (width, height) = image.dimensions();

    let mut stripe_rows = 0;
    for y in 0..height {
        let mut stripe_hits = 0;
        let mut page_hits = 0;
        for x in 8..width.saturating_sub(8) {
            let color = pixel(&image, x, y);
            if near(color, stripe_rgb, 2) {
                stripe_hits += 1;
            }
            if near(color, page_rgb, 2) {
                page_hits += 1;
            }
        }
        if stripe_hits > (width / 3) && stripe_hits > page_hits {
            stripe_rows += 1;
        }
    }

    assert!(
        stripe_rows < 8,
        "markdown tables should not paint zebra row blocks, stripe_rows={stripe_rows}"
    );
}

#[test]
fn markdown_table_header_fill_stays_in_the_header_row() {
    let image =
        render("| 步骤 | 结果 |\n| --- | --- |\n| 打开页面 | 标题正确 |\n| 截图 | 全页 PNG |\n");
    let theme = Theme::light();
    let header = theme.palette.flattened_bg(theme.palette.surface_inset);
    let header_rgb = [header.r(), header.g(), header.b()];
    let (width, height) = image.dimensions();

    let mut fill_rows = Vec::new();
    for y in 0..height {
        let mut hits = 0;
        for x in 24..width.saturating_sub(24) {
            if near(pixel(&image, x, y), header_rgb, 3) {
                hits += 1;
            }
        }
        if hits > width / 3 {
            fill_rows.push(y);
        }
    }
    assert!(
        fill_rows.len() >= 8,
        "header row should paint a surface_inset band, rows={fill_rows:?}"
    );
    let fill_top = fill_rows[0];
    let fill_bottom = *fill_rows.last().unwrap();
    assert!(
        fill_bottom - fill_top < 32,
        "header fill should stay on the header row, span={}",
        fill_bottom - fill_top + 1
    );

    // The first body row starts below the header hairline. Its band must not
    // reuse the header wash.
    let body_y = (fill_bottom + 10).min(height - 1);
    let mut body_hits = 0;
    for x in 24..width.saturating_sub(24) {
        if near(pixel(&image, x, body_y), header_rgb, 3) {
            body_hits += 1;
        }
    }
    assert!(
        body_hits < width / 6,
        "header fill crossed into the next row at y={body_y}, hits={body_hits}"
    );
}
