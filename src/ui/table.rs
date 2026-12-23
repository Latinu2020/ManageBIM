//! The common table component of the application (Clash Detective, TimeLiner, ...).
//!
//! It provides three things, the same in all tables:
//!  * **draggable columns (stretch)** - the user drags the separator in the header to
//!    change the width of a column; `Column::exact` would lock the width, that is why
//!    `Column::initial` plus `TableBuilder::resizable(true)` is used;
//!  * **rename with right click > Rename** - the name box gets focus automatically;
//!  * the same alternating stripes and row click sensitivity, everywhere.
//!
//! Creating a row stays with each table („➕ Add Test", „➕ Task"), because
//! the names and default values differ from table to table.

use eframe::egui;
use egui_extras::{Column, TableBuilder};

/// `TableBuilder` with the common settings: alternating stripes, columns resizable
/// by dragging the separator in the header, and row click.
pub fn table<'a>(ui: &'a mut egui::Ui) -> TableBuilder<'a> {
    TableBuilder::new(ui).striped(true).resizable(true).sense(egui::Sense::click())
}

/// Text column: the previous default width, draggable, with the content clipped
/// if it does not fit (otherwise a column would widen by itself to the long text).
pub fn text(width: f32) -> Column {
    Column::initial(width).clip(true)
}

/// Narrow column for numbers (counters) - draggable.
pub fn num(width: f32) -> Column {
    Column::initial(width)
}

/// Right click > Rename: marks row `row` as being renamed.
/// It is called from inside `row.response().context_menu(...)`.
pub fn rename_item(ui: &mut egui::Ui, renaming: &mut Option<usize>, row: usize) {
    if ui.button(crate::i18n::tr("✏ Rename")).clicked() {
        *renaming = Some(row);
        ui.close();
    }
}

/// A one-line text box for a table cell: it looks like text until the mouse is over it or it is being edited,
/// so a table with many editable cells reads as a table, not as a form.
pub fn cell_edit<'a>(ui: &egui::Ui, buf: &'a mut String) -> egui::TextEdit<'a> {
    let over = ui.rect_contains_pointer(ui.available_rect_before_wrap());
    let edited = ui.memory(|m| m.has_focus(ui.next_auto_id()));
    let edit = egui::TextEdit::singleline(buf).desired_width(f32::INFINITY);
    if over || edited { edit } else { edit.background_color(egui::Color32::TRANSPARENT) }
}

/// Whether the name of this row is being edited in [`name_cell`] (its buffer lives only while the box has focus).
pub fn name_cell_open(ui: &egui::Ui, key: egui::Id, row: usize) -> bool {
    ui.data(|d| d.get_temp::<String>(key.with(("name_cell", row))).is_some())
}

/// The name cell: the text box that renames inline (Enter or a click
/// outside confirms). If `renaming` points to this row, the box gets the focus
/// automatically - that is why it does not need to be pressed twice.
///
/// Returns the new name when the user confirmed a change; the caller
/// will apply it **after** the table row (otherwise the borrow on `self` would be violated).
pub fn name_cell(ui: &mut egui::Ui, key: egui::Id, row: usize, renaming: &mut Option<usize>, name: &str) -> Option<String> {
    let focus = *renaming == Some(row);
    if focus {
        *renaming = None;
    }
    // the buffer stays in egui memory while the box has focus (it is not lost on re-render)
    let buf_id = key.with(("name_cell", row));
    let mut buf: String = ui.data(|d| d.get_temp(buf_id)).unwrap_or_else(|| name.to_string());
    let edit = cell_edit(ui, &mut buf);
    let resp = ui.add(edit);
    if focus {
        resp.request_focus();
        // the focus may come only on the next frame: until then the buffer says that the cell is being edited
        ui.data_mut(|d| d.insert_temp(buf_id, buf));
        return None;
    }
    if resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(buf_id, buf.clone()));
        return None;
    }
    if resp.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(buf_id));
        let new = buf.trim().to_string();
        if !new.is_empty() && new != name {
            return Some(new);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list that shows a label until the row is renamed: the text box must open, stay open and hold the focus.
    #[test]
    fn the_name_box_stays_open_after_rename() {
        let ctx = egui::Context::default();
        let key = egui::Id::unique("test_names");
        let mut renaming = Some(0);
        for frame in 0..4 {
            let mut open = false;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                open = renaming == Some(0) || name_cell_open(ui, key, 0);
                if open {
                    assert_eq!(name_cell(ui, key, 0, &mut renaming, "Structure vs HVAC"), None);
                }
            });
            out.textures_delta.clear();
            assert!(open, "closed at frame {frame}");
        }
        assert_eq!(renaming, None);
        assert!(ctx.memory(|m| m.focused().is_some()));
    }
}
