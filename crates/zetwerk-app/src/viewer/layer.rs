//! Navigation from the top bar. Pages preview a position without changing
//! the editing cursor. Existing pickers own their queries and nested paths.
use super::{Paging, Panes, Quad, Scene, TextureId, Viewer, solid, texture};
use crate::editor;
use crate::keys::{Key, KeyPress};
use crate::ui::tokens as t;
use std::fmt::Write as _;
use zetwerk_render::{PixelRegion, page_size_px, tiles};

const PLACES: &[(char, &str, &str)] = &[
    ('p', "Pages", ""),
    ('o', "Outline", "outline"),
    ('f', "Files", "files"),
    ('r', "References", "sources"),
    ('i', "Insert", ""),
    ('s', "Styles", "styles"),
    ('c', "Changes", "changes list"),
    ('a', "Agents", "ai"),
    (',', "Settings", "set"),
    ('d', "Document", "doc"),
    ('n', "Recent", "recent"),
    ('b', "Help", "help"),
];

#[derive(Default)]
pub(super) struct Layer {
    view: View,
    chosen: usize,
    keys: bool,
    first: usize,
    columns: usize,
}

#[derive(Default)]
enum View {
    #[default]
    Closed,
    Home,
    Pages {
        chosen: usize,
        top: f64,
        slide: usize,
        panes: Panes,
    },
    Child,
}

impl Viewer {
    pub(super) fn feedback_rows(&self) -> Option<super::interaction::Rows> {
        if self.is_picking() {
            return self.picker_rows();
        }
        if self.is_setting() {
            return self.setting_feedback();
        }
        match self.layer.view {
            View::Home => {
                let cols = self.home_columns();
                Some((
                    "Navigation",
                    cols,
                    PLACES.len(),
                    self.layer.chosen,
                    self.pane_width() / cols as f64,
                    t::ROW,
                    false,
                ))
            }
            View::Pages { chosen, .. } => Some((
                "Pages",
                self.layer.columns,
                self.layer.columns.min(self.layout.pages.len()),
                chosen.saturating_sub(self.layer.first),
                t::THUMB,
                self.preview_height(),
                false,
            )),
            _ => None,
        }
    }

    pub(super) fn row_label(&self, view: &str, index: usize) -> Option<String> {
        match view {
            "Navigation" => PLACES
                .get(index)
                .map(|(key, name, _)| format!("{name} · Space {key}")),
            "Pages" => Some(format!("Page {}", self.layer.first + index + 1)),
            "Settings" => self.setting_label(index),
            _ => self.picker_label(index),
        }
    }

    pub(super) fn actions_at_cursor(&mut self) {
        use super::assist::Target;
        let mut actions = vec![
            ("Insert …", "navigate insert"),
            ("Styles …", "navigate styles"),
            ("Add a note …", "note"),
            ("Ask about this text …", "ask"),
        ];
        if !self.problems.is_empty() {
            actions.insert(0, ("Explain the error …", "why"));
        }
        if self.ai_focused() {
            actions = vec![
                ("Ask a question …", "ask"),
                ("Review notes …", "notes"),
                ("Close agents", "ai"),
            ];
        }
        actions.push(("All commands …", "help"));
        self.layer.view = View::Child;
        self.open_picker(
            "Actions",
            actions
                .into_iter()
                .map(|(label, command)| (label.to_owned(), Target::Command(command.to_owned())))
                .collect(),
            0,
        );
    }

    /// Named paths use the same dispatch as Space, even without a window.
    pub(super) fn navigation_command(&mut self, command: &str) -> bool {
        if command == "actions" && self.editor.is_some() {
            self.actions_at_cursor();
            return true;
        }
        let Some(name) = command
            .strip_prefix("navigate")
            .filter(|s| s.is_empty() || s.starts_with(' '))
        else {
            return false;
        };
        let name = name.trim();
        if self.editor.is_none() {
            self.notice("Open a document first");
            return true;
        }
        self.home();
        if !name.is_empty() {
            if let Some(i) = PLACES.iter().position(|(key, label, _)| {
                label.eq_ignore_ascii_case(name) || name == key.to_string()
            }) {
                self.open_place(i);
            } else {
                self.notice(format!("Unknown destination · {name}"));
            }
        }
        true
    }

    pub(super) fn layer_open(&self) -> bool {
        !matches!(self.layer.view, View::Closed)
    }

    pub(super) fn layer_title(&self) -> Option<String> {
        let path = match self.layer.view {
            View::Home => return Some(String::from("Document")),
            View::Pages { .. } => "Pages",
            _ if self.is_setting() => "Settings",
            _ => self.picker_title()?,
        };
        let mut letters = path.chars();
        let initial = letters.next()?.to_uppercase();
        Some(format!("Document   ›   {initial}{}", letters.as_str()))
    }

    fn home(&mut self) {
        if let View::Pages {
            top, slide, panes, ..
        } = self.layer.view
        {
            self.panes = panes;
            self.slide = slide;
            self.arrange();
            self.view.top = top;
            self.view.clamp(&self.layout);
        }
        self.layer.view = View::Home;
    }

    fn open_place(&mut self, index: usize) {
        let Some(&(key, _, command)) = PLACES.get(index) else {
            return;
        };
        self.layer.chosen = index;
        self.layer.view = View::Child;
        match key {
            'p' => {
                if self.layout.pages.is_empty() {
                    self.layer.view = View::Closed;
                    self.notice("There are no pages yet");
                    return;
                }
                let chosen = self.view.current_page(&self.layout).unwrap_or(0);
                self.layer.view = View::Pages {
                    chosen,
                    top: self.view.top,
                    slide: self.slide,
                    panes: self.panes,
                };
                if self.shown_panes() == Panes::Source {
                    self.panes = Panes::Page;
                    self.arrange();
                }
                self.preview(chosen);
                return;
            }
            'i' => {
                let Some(editor) = self.editor.as_ref() else {
                    self.home();
                    return;
                };
                let at = editor.cursor();
                let (before, after) = crate::typst_text::around(editor.text(), at, at);
                let items = crate::typst_text::TEXT_INSERTS
                    .iter()
                    .map(|insert| {
                        let (text, within) = crate::typst_text::insert_text(insert, before, after);
                        (
                            insert.name.to_owned(),
                            super::assist::Target::Put {
                                text,
                                within,
                                typed: 0,
                            },
                        )
                    })
                    .collect();
                self.open_picker("Insert", items, 0);
            }
            _ => self.execute(command),
        }
        self.layer_return(false);
    }

    pub(super) fn layer_return(&mut self, back: bool) {
        if matches!(self.layer.view, View::Child) && !self.is_picking() && !self.is_setting() {
            if back {
                self.home();
            } else {
                self.layer.view = View::Closed;
            }
        }
    }

    fn preview(&mut self, page: usize) {
        match self.paging {
            Paging::Slides => self.show_slide(page),
            Paging::Scroll => self.view.scroll_to_page(page, &self.layout),
        }
    }

    pub(super) fn layer_key(&mut self, press: KeyPress) -> bool {
        if self.is_presenting()
            || self.grid.is_some()
            || self.is_reviewing()
            || self.is_jumping()
            || self.is_retyping()
            || self.confirming()
            || self.vim.cells.has_block()
        {
            return false;
        }
        if self.is_picking() || self.is_setting() {
            return false;
        }
        if press.alt || press.ctrl {
            return self.layer_open();
        }
        match self.layer.view {
            View::Closed => {
                if press.key != Key::Char(' ')
                    || !self
                        .editor
                        .as_ref()
                        .is_some_and(|e| e.mode() == editor::Mode::Normal && e.is_idle())
                {
                    return false;
                }
                self.layer = Layer {
                    view: View::Home,
                    ..Layer::default()
                };
                self.message = None;
                self.tooltip = None;
            }
            View::Child => return false,
            View::Home => {
                let n = PLACES.len();
                let cols = self.home_columns();
                let at = self.layer.chosen;
                match press.key {
                    Key::Escape | Key::Char(' ') => self.layer.view = View::Closed,
                    Key::Char('?') => self.layer.keys = !self.layer.keys,
                    Key::Char('h' | '{') | Key::Left | Key::BackTab => {
                        self.layer.chosen = (at + n - 1) % n;
                    }
                    Key::Char('l' | '}') | Key::Right | Key::Tab => {
                        self.layer.chosen = (at + 1) % n;
                    }
                    Key::Char('k') | Key::Up => self.layer.chosen = (at + n - cols) % n,
                    Key::Char('j') | Key::Down => self.layer.chosen = (at + cols) % n,
                    Key::Home | Key::Char('g') => self.layer.chosen = 0,
                    Key::End | Key::Char('G') => self.layer.chosen = n - 1,
                    Key::Char(c @ '1'..='9') => self.layer.chosen = c as usize - '1' as usize,
                    Key::Enter => self.open_place(at),
                    Key::Char(c) => {
                        if let Some(i) = PLACES.iter().position(|p| p.0 == c) {
                            self.open_place(i);
                        }
                    }
                    _ => {}
                }
            }
            View::Pages { chosen, .. } => {
                let last = self.layout.pages.len().saturating_sub(1);
                let next = match press.key {
                    Key::Escape => {
                        self.home();
                        return true;
                    }
                    Key::Enter => {
                        self.layer.view = View::Closed;
                        self.goto_page(chosen);
                        return true;
                    }
                    Key::Char('h' | 'k' | ',' | '{') | Key::BackTab | Key::Left | Key::Up => {
                        chosen.saturating_sub(1)
                    }
                    Key::Char('l' | 'j' | '.' | '}') | Key::Tab | Key::Right | Key::Down => {
                        chosen + 1
                    }
                    Key::Char('g') | Key::Home => 0,
                    Key::Char('G') | Key::End => last,
                    Key::Char(c @ '1'..='9') => self.layer.first + (c as usize - '1' as usize),
                    Key::Char('?') => {
                        self.layer.keys = !self.layer.keys;
                        return true;
                    }
                    _ => return true,
                }
                .min(last);
                if let View::Pages { chosen, .. } = &mut self.layer.view {
                    *chosen = next;
                }
                self.preview(next);
            }
        }
        true
    }

    pub(super) fn layer_click(&mut self, (x, y): (f64, f64)) -> bool {
        let x = x / self.scale - t::PANE_GAP - t::PANE_PAD;
        let y = y / self.scale - t::PANE_GAP - t::PANE_PAD - t::PANE_HEAD;
        let width = self.pane_width();
        match self.layer.view {
            View::Home => {
                let down = y - self.home_height() - t::PANE_HEAD;
                if self.home_previews() && down >= 0.0 && down < self.preview_height() && x >= 0.0 {
                    let col = (x / t::THUMB) as usize;
                    let page = self.layer.first + col;
                    if col < self.layer.columns && page < self.layout.pages.len() {
                        self.layer.view = View::Closed;
                        self.goto_page(page);
                    }
                    return true;
                }
                let cols = self.home_columns();
                let index = (y / t::ROW).floor().max(0.0) as usize * cols
                    + (x * cols as f64 / width).floor().max(0.0) as usize;
                if x >= 0.0 && x < width && y >= 0.0 && index < PLACES.len() {
                    self.open_place(index);
                } else {
                    self.layer.view = View::Closed;
                }
            }
            View::Pages { .. } => {
                let col = (x / t::THUMB).floor().max(0.0) as usize;
                let index = self.layer.first + col;
                if x >= 0.0
                    && col < self.layer.columns
                    && y >= 0.0
                    && y < self.preview_height()
                    && index < self.layout.pages.len()
                {
                    self.layer.view = View::Closed;
                    self.goto_page(index);
                } else {
                    self.home();
                }
            }
            _ => return false,
        }
        true
    }

    fn home_height(&self) -> f64 {
        PLACES.len().div_ceil(self.home_columns()) as f64 * t::ROW
    }

    fn home_previews(&self) -> bool {
        !self.layout.pages.is_empty()
            && self.home_height() + 2.0 * t::PANE_HEAD + self.preview_height()
                <= self.layer_height()
    }

    pub(super) fn layer_wheel(&mut self, by: isize) -> bool {
        match self.layer.view {
            View::Pages { chosen, .. } => {
                let next = chosen
                    .saturating_add_signed(by)
                    .min(self.layout.pages.len().saturating_sub(1));
                if next == chosen {
                    return false;
                }
                if let View::Pages { chosen, .. } = &mut self.layer.view {
                    *chosen = next;
                }
                self.preview(next);
                true
            }
            View::Home => {
                let before = self.layer.chosen;
                self.layer.chosen = before.saturating_add_signed(by).min(PLACES.len() - 1);
                before != self.layer.chosen
            }
            _ => false,
        }
    }

    fn home_columns(&self) -> usize {
        if self.pane_width() >= 580.0 { 4 } else { 2 }
    }
    pub(super) fn pane_width(&self) -> f64 {
        (f64::from(self.window.0) / self.scale - 2.0 * (t::PANE_GAP + t::PANE_PAD)).max(1.0)
    }
    pub(super) fn layer_height(&self) -> f64 {
        (f64::from(self.window.1) * t::LAYER_LIMIT / self.scale - 2.0 * (t::PANE_GAP + t::PANE_PAD))
            .max(t::ROW)
    }
    fn preview_height(&self) -> f64 {
        (self.layer_height() - t::PANE_HEAD).clamp(t::ROW, 164.0)
    }
    pub(super) fn layer_ground(
        &self,
        scene: &mut Scene,
        has: &dyn Fn(TextureId) -> bool,
        height: f64,
    ) {
        let shift = height.round();
        // Keep the layout, zoom and scroll position. Translate paper and
        // text together so a preview starts below the open layer.
        for quad in &mut scene.quads {
            quad.y += shift as f32;
        }
        for rect in scene
            .paper
            .pages
            .iter_mut()
            .chain(&mut scene.paper.pictures)
        {
            rect[1] += shift as f32;
        }
        let mut frame = self.frame();
        frame.top += shift as u32;
        let start = scene.quads.len();
        frame.paint(scene, has);
        for quad in &mut scene.quads[start..] {
            quad.y += shift as f32;
        }
    }
    pub(super) fn navigation(&mut self, scene: &mut Scene, has: &dyn Fn(TextureId) -> bool) {
        let width = self.pane_width();
        let mut content = String::new();
        let mut pages = None;
        let (heading, height) = match self.layer.view {
            View::Home => {
                let cols = self.home_columns();

                let _ = writeln!(content, "#grid(columns: {cols}, rows: {}pt,", t::ROW);
                for (i, (key, name, _)) in PLACES.iter().enumerate() {
                    let hint = if self.layer.keys {
                        key.to_string()
                    } else {
                        String::new()
                    };
                    let row = crate::chrome::list_row(
                        name,
                        &hint,
                        i == self.layer.chosen && !self.separate_band(),
                    );
                    let _ = writeln!(content, "{row},");
                }
                content.push(')');
                let mut height = self.home_height();
                if self.home_previews() {
                    let _ = writeln!(
                        content,
                        "\n#block(height: {}pt, inset:(x:8pt), align(horizon, text(size: {}pt, weight: 700)[Pages · {}]))",
                        t::PANE_HEAD,
                        t::SMALL,
                        self.layout.pages.len()
                    );
                    pages = self.view.current_page(&self.layout);
                    height += t::PANE_HEAD + self.preview_height();
                }
                ("Go to".to_owned(), height)
            }
            View::Pages { chosen, .. } => {
                let n = self.layout.pages.len();
                let hint = if self.layer.keys {
                    " · h l to preview · Enter to open · Escape to go back"
                } else {
                    ""
                };
                pages = Some(chosen);
                (format!("Pages · {n}{hint}"), self.preview_height())
            }
            _ => return,
        };
        let panel = crate::chrome::pane(&heading, &content, width, height);
        self.card(scene, has, &panel);
        if let Some(chosen) = pages {
            let n = self.layout.pages.len();
            self.layer.columns = (width / t::THUMB).floor().max(1.0) as usize;
            self.layer.first = chosen
                .saturating_sub(self.layer.columns / 2)
                .min(n.saturating_sub(self.layer.columns));
            self.thumbnails(scene, has, chosen, height);
        }
    }

    fn thumbnails(
        &mut self,
        scene: &mut Scene,
        has: &dyn Fn(TextureId) -> bool,
        chosen: usize,
        height: f64,
    ) {
        let Some(doc) = self.document.clone() else {
            return;
        };
        let scale = self.scale;
        let x0 = t::PANE_GAP + t::PANE_PAD;
        let y0 = (x0 + t::PANE_HEAD + height - self.preview_height()) * scale;
        let height = self.preview_height();
        let start = self.layer.first;
        for (i, page) in doc
            .pages()
            .iter()
            .enumerate()
            .skip(start)
            .take(self.layer.columns)
        {
            let x = (x0 + (i - start) as f64 * t::THUMB) * scale;
            let number = (i + 1).to_string();
            let cell = crate::chrome::preview_cell(
                &number,
                i == chosen
                    && !(self.separate_band() && matches!(self.layer.view, View::Pages { .. })),
                height,
            );
            self.render_panel(scene, has, &cell, None, |_| (x, y0));
            let (w, h) = page_size_px(page, 1.0);
            let zoom = scale
                * ((t::THUMB - 16.0) / f64::from(w.max(1)))
                    .min((height - t::ROW - 8.0).max(1.0) / f64::from(h.max(1)));
            let (width, height_px) = page_size_px(page, zoom);
            let x = (x + (t::THUMB * scale - f64::from(width)) / 2.0).round();
            let y = (y0 + ((height - t::ROW) * scale - f64::from(height_px)) / 2.0).round();
            solid(
                scene,
                has,
                super::PAPER,
                (x, y, f64::from(width), f64::from(height_px)),
            );
            for tile in tiles(
                page,
                zoom,
                PixelRegion {
                    x: 0,
                    y: 0,
                    width,
                    height: height_px,
                },
            ) {
                if has(texture(tile.key)) {
                    scene.quads.push(Quad {
                        texture: texture(tile.key),
                        x: (x + f64::from(tile.region.x)) as f32,
                        y: (y + f64::from(tile.region.y)) as f32,
                        width: tile.region.width as f32,
                        height: tile.region.height as f32,
                    });
                } else {
                    scene.wanted.push(tile);
                }
            }
        }
    }
}

impl Viewer {
    pub(super) fn bar_click(&mut self, x: f64) {
        if self.is_picking() || self.is_setting() || self.layer_open() {
            self.key(KeyPress::plain(Key::Escape));
        } else if x < self.scale * 300.0 {
            self.layer_key(KeyPress::plain(Key::Char(' ')));
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "display fixtures must render")]
mod tests {
    use super::super::tests::{editing, press};
    use super::*;

    const PAPER: &str = "= The coast\n\nEvery path led back to the sea.\n\n$ sum_(n=1)^infinity 1/n^2 = pi^2/6 $\n#pagebreak()\n= The tide\n\nThe wind changed.\n#pagebreak()\n= Home\n\nThe light returned.";

    #[test]
    fn previews_are_reversible_and_work_before_the_first_frame() {
        let (mut viewer, dir) = editing(PAPER);
        press(&mut viewer, "gsgs");
        let before = viewer.view;
        let cursor = viewer.editor.as_ref().unwrap().cursor();
        press(&mut viewer, "<Space>pl");
        assert!(viewer.view.top > before.top);
        assert_eq!(viewer.editor.as_ref().unwrap().cursor(), cursor);
        assert!(
            viewer
                .scene(&|_| false)
                .wanted
                .iter()
                .any(|tile| tile.region.width < 150)
        );
        press(&mut viewer, "<Esc>");
        assert_eq!(viewer.view, before);
        assert!(viewer.layer_open());
        press(&mut viewer, "<Esc><Space>pl<CR>");
        assert!(!viewer.layer_open());
        assert!(viewer.editor.as_ref().unwrap().cursor() > cursor);
        assert_eq!(viewer.text(), Some(PAPER));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn space_in_text_and_pending_commands_remains_text() {
        let (mut viewer, dir) = editing("one two\n");
        press(&mut viewer, "f<Space>iA");
        viewer.bar_click(40.0);
        press(&mut viewer, " B<Esc>");
        assert!(!viewer.layer_open());
        assert_eq!(viewer.text(), Some("oneA B two\n"));
        press(&mut viewer, "<Space>o");
        assert!(!viewer.layer_open());
        press(&mut viewer, "<Space>i<CR>");
        assert!(viewer.text().unwrap().contains('$'));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn layer_picker_navigation_and_search_are_separate() {
        let (mut viewer, dir) = editing(PAPER);
        press(&mut viewer, "<Space>ij/heading<Esc><Esc>");
        assert!(matches!(viewer.layer.view, View::Home));
        press(&mut viewer, "ij<CR>");
        assert!(viewer.text().unwrap().contains("#math.equation("));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn navigation_at_desktop_sizes() {
        let (mut viewer, dir) = editing(PAPER);
        for width in [400, 768, 1536] {
            viewer.resize((width * 5 / 4, 1200), 1.25);
            for (name, keys) in [
                ("split", ""),
                ("page", "gsgs"),
                ("home", "<Space>"),
                ("keys", "?"),
                ("pages", "p"),
                ("outline", "<Esc>o"),
                ("settings", "<Esc>,"),
                ("ai", "<Esc>a"),
                ("insert", "qgs<Space>i"),
                ("styles", "<Esc>s"),
            ] {
                press(&mut viewer, keys);
                let scene = viewer.scene(&|_| false);
                assert!(
                    scene.images.iter().any(|image| image.pixmap.height() == 43
                        && image.pixmap.width() == width * 5 / 4),
                    "{width} {name} has a bar"
                );
                if matches!(
                    name,
                    "home" | "keys" | "pages" | "outline" | "settings" | "insert" | "styles"
                ) {
                    let pane = scene.quads.iter().find(|q| {
                        (q.y - 53.0).abs() < 1.0
                            && (q.x - 10.0).abs() < 1.0
                            && q.width > width as f32
                    });
                    assert!(
                        pane.is_some_and(|q| q.height <= 816.0),
                        "{name} {width} {:#?}",
                        scene.quads
                    );
                }
                if let Some(path) = std::env::var_os("ZETWERK_PREVIEW_DIR") {
                    capture(
                        &mut viewer,
                        scene,
                        &std::path::PathBuf::from(path).join(format!("{name}-{width}.png")),
                    );
                }
            }
            press(&mut viewer, "<Esc><Esc>");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Optional README captures, using the same real page and chrome tiles.
    #[test]
    #[ignore = "writes PNGs in ZETWERK_PREVIEW_DIR"]
    fn paper_screenshots() {
        let path = std::path::PathBuf::from(std::env::var_os("ZETWERK_PREVIEW_DIR").unwrap());
        let (mut viewer, dir) = editing(include_str!("../../../zetwerk-corpus/docs/paper.typ"));
        viewer.resize((1440, 900), 1.0);
        for (name, keys) in [
            ("split", "/averaging<CR>"),
            ("navigation", "<Space>?"),
            ("page", "<Esc>gsgsi"),
        ] {
            press(&mut viewer, keys);
            let scene = viewer.scene(&|_| false);
            capture(&mut viewer, scene, &path.join(format!("{name}.png")));
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    fn capture(viewer: &mut Viewer, scene: Scene, path: &std::path::Path) {
        use tiny_skia::{Pixmap, PixmapPaint, Transform};
        let mut images = std::collections::HashMap::new();
        for image in scene.images {
            images.insert(image.id, image.pixmap);
        }
        for tile in scene.wanted {
            images.insert(texture(tile.key), std::sync::Arc::new(tile.render()));
        }
        let mut frame = Pixmap::new(viewer.window.0, viewer.window.1).unwrap();
        for q in viewer.scene(&|id| images.contains_key(&id)).quads {
            let Some(image) = images.get(&q.texture) else {
                continue;
            };
            let transform = Transform::from_scale(
                q.width / image.width() as f32,
                q.height / image.height() as f32,
            )
            .post_translate(q.x, q.y);
            frame.draw_pixmap(
                0,
                0,
                image.as_ref().as_ref(),
                &PixmapPaint::default(),
                transform,
                None,
            );
        }
        frame.save_png(path).unwrap();
    }
}
