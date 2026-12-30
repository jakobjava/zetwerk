//! The wheel moves what the pointer is over: a pane, a list, the pages.

use std::fmt::Write as _;

use super::*;

/// The middle of the panel drawn last, which is the list over all else.
fn over_the_list(viewer: &mut Viewer) -> (f64, f64) {
    let _ = viewer.scene(&|_| false);
    let Some(&(left, top, width, height)) = viewer.pointer.panels.last() else {
        panic!("no panel drawn");
    };
    (
        left + width / 2.0,
        f64::from(viewer.status_height()) + top + height / 2.0,
    )
}

#[test]
fn over_the_source_the_wheel_moves_the_source_and_not_the_pages() {
    let mut text = String::new();
    for line in 1..=200 {
        let _ = writeln!(text, "line {line}");
    }
    let (mut viewer, directory) = editing(&text);
    assert_eq!(viewer.shown_panes(), Panes::Split);
    let _ = viewer.scene(&|_| false);
    let pages = viewer.where_shown();
    let (_, visible) = viewer.source_size;
    let row = viewer.source_metrics.2;
    let at = (20.0, 100.0);
    // Ten rows down: the first ten leave the pane, and the cursor with
    // them, kept the margin off its top.
    assert!(viewer.wheel(0.0, 10.0 * row, at));
    let _ = viewer.scene(&|_| false);
    assert_eq!(viewer.where_shown(), pages, "the pages stay");
    let top = viewer.editor.as_mut().unwrap().scroll_into_view(
        viewer.source_size.0,
        visible,
        SCROLL_MARGIN,
    );
    assert_eq!(top, 10);
    assert_eq!(viewer.state().editing.unwrap().line, 10 + SCROLL_MARGIN + 1);
    // A touchpad, a pixel at a time: it adds up to rows.
    for _ in 0..(row as usize * 2) {
        viewer.wheel(0.0, 1.0, at);
    }
    let _ = viewer.scene(&|_| false);
    assert_eq!(viewer.where_shown(), pages);
    let line = viewer.state().editing.unwrap().line;
    assert!((12..=13).contains(&(line - SCROLL_MARGIN - 1)), "{line}");
    // Up again, further than there is: the cursor stays where it was
    // put while it is in the pane.
    assert!(viewer.wheel(0.0, -1000.0 * row, at));
    let _ = viewer.scene(&|_| false);
    assert_eq!(viewer.state().editing.unwrap().line, line);
    assert!(!viewer.wheel(0.0, -10.0 * row, at), "the top is the top");
    // To the end, and no further than the keys take it: the last line
    // the margin off the bottom.
    assert!(viewer.wheel(0.0, 1000.0 * row, at));
    let _ = viewer.scene(&|_| false);
    assert_eq!(
        viewer.state().editing.unwrap().line,
        200 - visible + 2 * SCROLL_MARGIN + 1
    );
    assert!(!viewer.wheel(0.0, 10.0 * row, at));
    // Over the pages, the pages.
    let pages_at = (f64::from(viewer.window.0) - 20.0, 100.0);
    assert!(viewer.wheel(0.0, 50.0, pages_at));
    assert_ne!(viewer.where_shown(), pages);
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn over_the_ai_pane_the_wheel_moves_the_pane() {
    let (mut viewer, directory) = editing("A paragraph.\n\nAnother.\n");
    press(&mut viewer, "gI");
    for question in 0..30 {
        press(&mut viewer, &format!("iquestion {question}?<CR>"));
    }
    press(&mut viewer, "zR<C-w>h");
    assert!(!viewer.ai_focused());
    let _ = viewer.scene(&|_| false);
    let pages = viewer.where_shown();
    let at = (f64::from(viewer.window.0) - 30.0, 100.0);
    let step = super::super::ai_pane::ROW * viewer.scale;
    assert!(viewer.wheel(0.0, 20.0 * step, at));
    let _ = viewer.scene(&|_| false);
    assert_eq!(viewer.ai_top(), 20, "the pane moved where it was turned");
    assert_eq!(viewer.where_shown(), pages, "the pages stay");
    assert!(!viewer.ai_focused(), "the keys stay with the page");
    assert!(viewer.wheel(0.0, -1000.0 * step, at));
    let _ = viewer.scene(&|_| false);
    assert_eq!(viewer.ai_top(), 0);
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn over_the_document_manager_the_wheel_goes_down_its_list() {
    let (mut viewer, directory) = editing("Words.\n");
    press(&mut viewer, "gD");
    let first = viewer
        .picker
        .as_ref()
        .unwrap()
        .chosen_label()
        .map(str::to_owned);
    let pages = viewer.where_shown();
    let at = over_the_list(&mut viewer);
    let step = crate::ui::tokens::ROW * viewer.scale;
    assert!(viewer.wheel(0.0, 3.0 * step, at));
    let picker = viewer.picker.as_ref().unwrap();
    assert_ne!(picker.chosen_label().map(str::to_owned), first);
    assert_eq!(viewer.where_shown(), pages, "the pages stay");
    // Up past the top: the first, not the last.
    assert!(viewer.wheel(0.0, -100.0 * step, at));
    let picker = viewer.picker.as_ref().unwrap();
    assert_eq!(picker.chosen_label().map(str::to_owned), first);
    assert!(!viewer.wheel(0.0, -3.0 * step, at));
    let _ = std::fs::remove_dir_all(directory);
}
