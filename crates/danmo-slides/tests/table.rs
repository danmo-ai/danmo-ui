//! Slides table structure editing at the model and ribbon level.

use danmo_slides::{Presentation, SlidesView};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

const TABLE: &[u8] = include_bytes!("../../../assets/samples/table.pptx");

fn table_shape(presentation: &Presentation) -> String {
    presentation
        .shape_summaries(1)
        .into_iter()
        .find(|shape| presentation.table_dimensions(1, &shape.id).is_some())
        .expect("table shape")
        .id
}

fn view_table_shape(view: &SlidesView) -> String {
    table_shape(view.presentation())
}

#[test]
fn inserts_and_deletes_table_rows_and_columns() {
    let mut presentation = Presentation::from_bytes(TABLE.to_vec()).expect("presentation");
    let shape_id = table_shape(&presentation);
    assert_eq!(presentation.table_dimensions(1, &shape_id), Some((2, 2)));
    let (story_a1, text_a1) = presentation
        .table_cell_story(1, &shape_id, 0, 0)
        .expect("A1 story");
    assert_eq!(text_a1.trim(), "A1");
    assert_eq!(
        presentation.table_cell_of_story(1, &shape_id, &story_a1),
        Some((0, 0))
    );
    assert_eq!(
        presentation
            .table_cell_story(1, &shape_id, 1, 1)
            .map(|(_, text)| text.trim().to_owned()),
        Some("B2".to_owned())
    );
    presentation
        .insert_table_row(1, &shape_id, 0, true, &["A3".into(), "B3".into()])
        .expect("insert row");
    assert_eq!(presentation.table_dimensions(1, &shape_id), Some((3, 2)));
    let texts: Vec<String> = (0..3)
        .map(|row| {
            (0..2)
                .map(|column| {
                    presentation
                        .table_cell_story(1, &shape_id, row, column)
                        .map(|(_, text)| text.trim().to_owned())
                        .unwrap_or_default()
                })
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect();
    assert_eq!(texts, vec!["A1,B1", "A3,B3", "A2,B2"]);
    presentation
        .insert_table_column(
            1,
            &shape_id,
            0,
            false,
            &["L1".into(), "L2".into(), "L3".into()],
        )
        .expect("insert column");
    assert_eq!(presentation.table_dimensions(1, &shape_id), Some((3, 3)));
    assert_eq!(
        presentation
            .table_cell_story(1, &shape_id, 0, 0)
            .map(|(_, text)| text.trim().to_owned()),
        Some("L1".to_owned())
    );
    let saved = presentation.save_bytes().expect("save");
    let mut reopened = Presentation::from_bytes(saved).expect("reopen");
    let shape_id = table_shape(&reopened);
    assert_eq!(reopened.table_dimensions(1, &shape_id), Some((3, 3)));
    assert_eq!(
        reopened
            .table_cell_story(1, &shape_id, 0, 1)
            .map(|(_, text)| text.trim().to_owned()),
        Some("A1".to_owned())
    );
    reopened
        .insert_table_column_copy_width(
            1,
            &shape_id,
            1,
            true,
            &["C1".into(), "C2".into(), "C3".into()],
        )
        .expect("copy-width column");
    assert_eq!(reopened.table_dimensions(1, &shape_id), Some((3, 4)));
    assert_eq!(
        reopened
            .table_cell_story(1, &shape_id, 0, 2)
            .map(|(_, text)| text.trim().to_owned()),
        Some("C1".to_owned())
    );
    reopened
        .delete_table_column(1, &shape_id, 2)
        .expect("delete copied column");
    reopened
        .delete_table_column(1, &shape_id, 0)
        .expect("delete column");
    assert_eq!(reopened.table_dimensions(1, &shape_id), Some((3, 2)));
    reopened
        .delete_table_row(1, &shape_id, 1)
        .expect("delete row");
    assert_eq!(reopened.table_dimensions(1, &shape_id), Some((2, 2)));
    reopened
        .delete_table_row(1, &shape_id, 0)
        .expect("delete row to one");
    reopened
        .delete_table_column(1, &shape_id, 0)
        .expect("delete column to one");
    assert_eq!(reopened.table_dimensions(1, &shape_id), Some((1, 1)));
    assert!(reopened.delete_table_row(1, &shape_id, 0).is_err());
    assert!(reopened.delete_table_column(1, &shape_id, 0).is_err());
}

#[test]
fn ribbon_edits_table_structure_on_selected_table() {
    let mut installed = false;
    let mut view = SlidesView::from_bytes(TABLE.to_vec()).expect("view");
    let shape_id = table_shape(view.presentation());
    view.select_shape(1, &shape_id);
    let mut harness = Harness::builder()
        .with_size([1360.0, 760.0])
        .build_ui_state(
            move |ui, view: &mut SlidesView| {
                if !installed {
                    danmo_ui_egui::install(ui.ctx());
                    installed = true;
                }
                view.show(ui);
            },
            view,
        );
    harness.run_steps(3);
    harness.get_by_label("表格行列").click();
    harness.run_steps(2);
    harness.get_by_label("下方插入行").click();
    harness.run_steps(5);
    let shape_id = view_table_shape(harness.state());
    assert_eq!(
        harness
            .state()
            .presentation()
            .table_dimensions(1, &shape_id),
        Some((3, 2))
    );
    assert!(harness.state().is_dirty());
    harness.get_by_label("表格行列").click();
    harness.run_steps(2);
    harness.get_by_label("右侧插入列").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .presentation()
            .table_dimensions(1, &shape_id),
        Some((3, 3))
    );
    harness.get_by_label("表格行列").click();
    harness.run_steps(2);
    harness.get_by_label("右侧插入同宽列").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .presentation()
            .table_dimensions(1, &shape_id),
        Some((3, 4))
    );
    harness.get_by_label("表格行列").click();
    harness.run_steps(2);
    harness.get_by_label("删除行").click();
    harness.run_steps(5);
    assert_eq!(
        harness
            .state()
            .presentation()
            .table_dimensions(1, &shape_id),
        Some((2, 4))
    );
    let saved = harness.state().presentation().save_bytes().expect("saved");
    let reopened = Presentation::from_bytes(saved).expect("reopen");
    let shape_id = table_shape(&reopened);
    assert_eq!(reopened.table_dimensions(1, &shape_id), Some((2, 4)));
}
