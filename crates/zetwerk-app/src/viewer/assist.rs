//! Help with writing: what could be typed here (a list to pick from
//! while typing), what the thing under the cursor is (`K`), where it is
//! defined (`gd`), and a list of the document's headings or labels to go
//! to (`go`).
//!
//! What Typst knows comes from its own tooling (`zetwerk_typst::complete`
//! and its neighbours); this is the keys and the lists.

use crate::ui::tokens as t;
use zetwerk_typst::Candidate;

use crate::typst_text::{Insert, MATH_INSERTS, TEXT_INSERTS};

use super::{Scene, TextureId, Viewer, chrome};
use crate::editor;
use crate::keys::{Key, KeyPress};

/// How many rows of a list are shown at once.
const LIST_ROWS: usize = 9;
/// How many lines of an explanation are shown, and how long a line.
const TOOLTIP_LINES: usize = 14;
const TOOLTIP_COLUMNS: usize = 84;

/// The list of what could be typed at the cursor.
pub(super) struct Completion {
    pub(super) candidates: Vec<Entry>,
    pub(super) chosen: usize,
}

/// One of the things that could be typed.
pub(super) struct Entry {
    pub(super) candidate: Candidate,
    /// The byte from which on it replaces what was typed.
    pub(super) from: usize,
    /// What it is, if it is one of the things of the insert menu and not
    /// a name Typst knows.
    pub(super) insert: Option<Insert>,
}

/// A list of places to go, narrowed by typing.
pub(super) struct Picker {
    title: &'static str,
    navigating: bool,
    caret: super::filter::Caret,
    hints: bool,
    count: Option<(usize, usize)>,
    /// What each is listed as and where it is.
    items: Vec<(String, Target)>,
    query: String,
    /// The items the query leaves, best first.
    shown: Vec<usize>,
    chosen: usize,
    /// The command Escape runs, where this list came of another: it
    /// leads back there.
    back: Option<String>,
    /// Where what is typed may be taken as it is (it is none of the
    /// items): the command it is handed to, which it is put behind.
    free: Option<String>,
    /// What may be typed for `free`; where nothing says, anything.
    accepts: Option<Accepts>,
    /// Whether the last item is what was typed, offered as itself.
    offered: bool,
}

/// What may be typed for a list that takes what is typed.
type Accepts = Box<dyn Fn(&str) -> bool + Send>;

/// Where an entry of a list leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    /// A byte of the file being edited.
    Offset(usize),
    /// A file of the project.
    File(std::path::PathBuf),
    /// A setting of the document manager: what it can be is put up.
    Choose(usize),
    /// What a setting of the document manager is to be: as it is
    /// written, and as it is called.
    Set {
        row: usize,
        value: String,
        told: String,
    },
    /// A command to run.
    Command(String),
    /// The beginning of a command, for the user to finish.
    Ask(String),
    /// Nowhere: the entry only tells something.
    Nothing,
    /// Text to put in at the cursor, in place of the last `typed`
    /// characters before it; the cursor goes `within` bytes into it.
    Put {
        text: String,
        within: usize,
        typed: usize,
    },
}

/// How deep below the document's folder files are looked for, and how
/// many are looked at.
const FILES_DEEP: usize = 4;
const FILES_SEEN: usize = 4000;

/// The calls whose first argument is a file, and what such files end in.
const FILE_CALLS: &[(&str, &[&str])] = &[
    (
        "image(\"",
        &["png", "jpg", "jpeg", "gif", "svg", "webp", "pdf"],
    ),
    ("bibliography(\"", &["bib", "yml", "yaml"]),
    ("include \"", &["typ"]),
];

/// The files in and below `folder` whose names end in one of `endings`,
/// as paths from `folder`.
fn files_below(folder: &std::path::Path, endings: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = 0;
    let mut folders = vec![(folder.to_path_buf(), 0)];
    while let Some((here, depth)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&here) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > FILES_SEEN {
                return found;
            }
            let path = entry.path();
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            if hidden {
                continue;
            }
            if path.is_dir() {
                if depth < FILES_DEEP && entry.file_name() != "target" {
                    folders.push((path, depth + 1));
                }
                continue;
            }
            let ending = path.extension().and_then(|ending| ending.to_str());
            let wanted = ending.is_some_and(|ending| {
                endings
                    .iter()
                    .any(|wanted| wanted.eq_ignore_ascii_case(ending))
            });
            if let (true, Ok(within)) = (wanted, path.strip_prefix(folder)) {
                found.push(within.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}

/// How well `query` is found in `text`, all its characters in their
/// order: more for characters that follow each other and that begin
/// words. `None` if it is not found.
pub(super) fn score(text: &str, query: &str) -> Option<i32> {
    let mut wanted = query.chars().flat_map(char::to_lowercase).peekable();
    let (mut score, mut run, mut before) = (0, 0, None::<char>);
    for c in text.chars() {
        let Some(next) = wanted.peek() else {
            break;
        };
        if c.to_lowercase().eq(std::iter::once(*next)) {
            wanted.next();
            run += 1;
            let begins = before.is_none_or(|before| !before.is_alphanumeric());
            score += run * 2 + if begins { 6 } else { 0 };
        } else {
            run = 0;
            score -= 1;
        }
        before = Some(c);
    }
    wanted.peek().is_none().then_some(score)
}

/// A line of `text` cut to `columns` characters.
pub(super) fn cut(text: &str, columns: usize) -> String {
    let mut shown: String = text.chars().take(columns).collect();
    if shown.len() < text.len() {
        shown.push('…');
    }
    shown
}

/// What an item of a list is, and (behind a tab) what it is now, each
/// cut where long: the second has what the first leaves of a row of a
/// hundred characters, so that what is said of a starter is said whole.
fn columns(label: &str) -> (String, String) {
    let (name, now) = label.split_once('\t').unwrap_or((label, ""));
    let room = 100 - name.chars().count().min(60);
    (cut(name, 70), cut(now, room))
}

/// The things of the insert menu that go with `typed`, each with how
/// well: behind a hash in running text, by their names in an equation.
/// `begun` is the byte the typed word begins at.
/// `own` are the user's own, for running text: they come first.
fn menu_entries(
    in_math: bool,
    hash: bool,
    typed: &str,
    begun: usize,
    own: &[Insert],
) -> Vec<(i32, Entry)> {
    let (inserts, own, from) = match (in_math, hash) {
        (false, true) => (TEXT_INSERTS, own, begun.saturating_sub(1)),
        (true, false) => (MATH_INSERTS, &[][..], begun),
        _ => return Vec::new(),
    };
    let mut entries = Vec::new();
    for insert in own.iter().chain(inserts) {
        // What begins as typed (in any of its words) before what Typst
        // knows by that beginning; what only has the letters in it,
        // behind that.
        let lower = typed.to_lowercase();
        let begins = insert.name.split(' ').any(|word| word.starts_with(&lower));
        let named = if insert.short == typed && !typed.is_empty() {
            Some(3000)
        } else if begins {
            Some(2000)
        } else if in_math {
            None
        } else {
            score(insert.name, typed).map(|score| 500 + score.clamp(0, 400))
        };
        let Some(score) = named else {
            continue;
        };
        let (text, cursor) = crate::typst_text::insert_text(insert, false, false);
        let candidate = Candidate {
            label: insert.name.to_owned(),
            kind: if insert.short.is_empty() {
                "insert"
            } else {
                insert.short
            },
            detail: Some(insert.body.replace('|', "").replace('\n', " ")),
            text,
            cursor,
        };
        let entry = Entry {
            candidate,
            from,
            insert: Some(*insert),
        };
        entries.push((score, entry));
    }
    entries
}

impl Viewer {
    /// A key that may be for a list on screen. Returns whether it was.
    pub(super) fn assist_key(&mut self, press: KeyPress) -> bool {
        self.tooltip = None;
        if self.jump_key(press) {
            return true;
        }
        if self.picker.is_some() {
            self.picker_key(press);
            self.history_looked();
            return true;
        }
        if self.review_key(press) {
            return true;
        }
        if let Some(taken) = self.hint_key(press) {
            return taken;
        }
        let typing = self
            .editor
            .as_ref()
            .is_some_and(|editor| editor.mode() == editor::Mode::Insert);
        if !typing {
            self.completion = None;
            return false;
        }
        self.refer_end(press);
        let next = matches!(
            (press.key, press.ctrl),
            (Key::Char('n'), true) | (Key::Down, _)
        );
        let previous = matches!(
            (press.key, press.ctrl),
            (Key::Char('p'), true) | (Key::Up | Key::BackTab, _)
        );
        let take = matches!(
            (press.key, press.ctrl),
            (Key::Tab, _) | (Key::Char('y'), true)
        );
        // Enter too, for a thing of the insert menu: nobody means a new
        // paragraph behind half a name.
        let chosen_insert = self.completion.as_ref().is_some_and(|completion| {
            let chosen = completion.candidates.get(completion.chosen);
            chosen.is_some_and(|entry| entry.insert.is_some())
        });
        let take = take || (press.key == Key::Enter && chosen_insert);
        let asked = matches!((press.key, press.ctrl), (Key::Char('n' | ' '), true));
        if self.refer_key(press) {
            return true;
        }
        let Some(completion) = &mut self.completion else {
            if asked {
                self.complete(true);
                if self.completion.is_none() {
                    self.notice("nothing to complete here");
                }
            }
            return asked;
        };
        let count = completion.candidates.len();
        if next {
            completion.chosen = (completion.chosen + 1) % count;
        } else if previous {
            completion.chosen = (completion.chosen + count - 1) % count;
        } else if take && self.typed_is_chosen() {
            // Nothing to take: the key is for the text.
            self.completion = None;
            return false;
        } else if take {
            self.take_completion();
        } else if matches!((press.key, press.ctrl), (Key::Char('e'), true)) {
            self.completion = None;
        } else {
            // Any other key is typed, and the list follows the typing.
            return false;
        }
        true
    }

    /// Brings the list of completions up to date with the text, after a
    /// key was typed: Typst is asked where a list is likely to be wanted
    /// (behind `#` and `@`), or wherever the user asked (`explicit`).
    pub(super) fn complete(&mut self, explicit: bool) {
        let was_open = self.completion.take().is_some();
        let Some(editor) = &self.editor else {
            return;
        };
        if editor.mode() != editor::Mode::Insert {
            return;
        }
        // `$` has begun an equation: the status line says how it is a
        // dollar sign instead (see `typst_text::typed`).
        let (text, cursor) = (editor.text(), editor.cursor());
        if text.get(cursor.saturating_sub(1)..cursor + 1) == Some("$$")
            && self.shown_panes() == super::Panes::Page
        {
            self.notice("an equation begun · $ again: a dollar sign");
        }
        if self.refer_complete() || self.latex_complete() {
            return;
        }
        let Some(editor) = &self.editor else {
            return;
        };
        let (text, cursor) = (editor.text(), editor.cursor());
        if let Some(sign) = crate::typst_text::hash_asked(editor.source(), cursor) {
            self.hash_complete(sign);
            return;
        }
        // The word being typed, and what stands before it.
        let begun = text[..cursor]
            .trim_end_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '-')
            .len();
        let trigger = text[..begun].chars().next_back();
        let typed = &text[begun..cursor];
        let source = editor.source().clone();
        // Where the word begins: right behind an equation, it is not in
        // it, though the dollar sign before it is.
        let in_math = crate::typst_text::is_in_equation(&source, begun);
        let hash = trigger == Some('#');
        // In an equation a list comes with the second letter: there,
        // nearly every word is a name of something.
        let naming = in_math && typed.chars().count() >= 2 && !hash;
        if !(explicit || was_open || naming || matches!(trigger, Some('#' | '@'))) {
            return;
        }
        // A list that was up goes when the word it was for is over.
        if typed.is_empty() && !explicit && !matches!(trigger, Some('#' | '@')) {
            return;
        }

        let mut entries = menu_entries(in_math, hash, typed, begun, &self.inserts);

        // And what Typst itself knows could stand here.
        self.project.set_source(source.clone());
        let world = self.project.snapshot();
        let document = self.whole.as_deref();
        let asked = explicit || naming;
        if let Some((from, mut candidates)) =
            zetwerk_typst::complete(&world, document, &source, cursor, asked)
            && let Some(typed) = source.text().get(from..cursor)
        {
            candidates.dedup_by(|a, b| a.label == b.label);
            for candidate in candidates {
                let label = candidate.label.trim_start_matches(['#', '@', '<']);
                // What begins as typed, letter for letter, before what
                // only does so but for its capitals.
                let begins = label
                    .to_lowercase()
                    .starts_with(&typed.to_lowercase())
                    .then_some(1000 + i32::from(label.starts_with(typed)));
                // In an equation, only what begins with what was typed.
                let found = begins.or_else(|| score(label, typed).filter(|_| !naming));
                if let Some(score) = found {
                    let entry = Entry {
                        candidate,
                        from,
                        insert: None,
                    };
                    entries.push((score, entry));
                }
            }
        }
        // The best first. Among equals: the things of the menu in their
        // order, Typst's names the shortest first (of two that begin as
        // typed, the shorter is the nearer).
        entries.sort_by_key(|(score, entry)| {
            let length = match entry.insert {
                Some(_) => 0,
                None => entry.candidate.label.len(),
            };
            (std::cmp::Reverse(*score), length)
        });
        if entries.is_empty() {
            return;
        }
        self.completion = Some(Completion {
            candidates: entries.into_iter().map(|(_, entry)| entry).collect(),
            chosen: 0,
        });
    }

    /// The list for what is typed behind a `#` on a page, which is
    /// written `\#` until something is chosen (see
    /// [`crate::typst_text::hash_asked`]), its backslash at byte `sign`:
    /// the things of the insert menu, then what Typst knows by the name
    /// typed, as if the sign were code. What is chosen takes the place of
    /// the sign and of all typed behind it.
    fn hash_complete(&mut self, sign: usize) {
        let Some(editor) = &self.editor else {
            return;
        };
        let (source, cursor) = (editor.source().clone(), editor.cursor());
        let text = source.text();
        let typed = text.get(sign + 2..cursor).unwrap_or_default();
        let mut entries = menu_entries(false, true, typed, sign + 1, &self.inserts);
        let mut code = source.clone();
        code.edit(sign..sign + 1, "");
        self.project.set_source(code.clone());
        let world = self.project.snapshot();
        // Put back: what else asks the project wants the text.
        self.project.set_source(source.clone());
        let document = self.whole.as_deref();
        if let Some((from, mut candidates)) =
            zetwerk_typst::complete(&world, document, &code, cursor - 1, false)
            && let Some(name) = text.get(from + 1..cursor)
            && let Some(before) = text.get(sign + 2..from + 1)
        {
            candidates.dedup_by(|a, b| a.label == b.label);
            let then = text[cursor..].chars().next().map(String::from);
            for mut candidate in candidates {
                let label = candidate.label.trim_start_matches(['#', '@', '<']);
                let begins = label
                    .to_lowercase()
                    .starts_with(&name.to_lowercase())
                    .then_some(1000 + i32::from(label.starts_with(name)));
                let Some(score) = begins.or_else(|| score(label, name)) else {
                    continue;
                };
                // Right before text, it ends where it ends.
                let mut put = format!("#{before}{}", candidate.text);
                if then
                    .as_deref()
                    .is_some_and(|then| crate::typst_text::goes_on_code(&put, then))
                {
                    put.push(';');
                }
                candidate.cursor += 1 + before.len();
                candidate.text = put;
                let entry = Entry {
                    candidate,
                    from: sign,
                    insert: None,
                };
                entries.push((score, entry));
            }
        }
        entries.sort_by_key(|(score, entry)| {
            let length = match entry.insert {
                Some(_) => 0,
                None => entry.candidate.label.len(),
            };
            (std::cmp::Reverse(*score), length)
        });
        self.completion = (!entries.is_empty()).then(|| Completion {
            candidates: entries.into_iter().map(|(_, entry)| entry).collect(),
            chosen: 0,
        });
    }

    /// Whether what is typed is the chosen completion already, whole.
    fn typed_is_chosen(&self) -> bool {
        let (Some(completion), Some(editor)) = (&self.completion, &self.editor) else {
            return false;
        };
        let Some(entry) = completion.candidates.get(completion.chosen) else {
            return false;
        };
        let typed = editor.text().get(entry.from..editor.cursor());
        entry.insert.is_none() && typed == Some(entry.candidate.text.as_str())
    }

    /// Puts the chosen completion into the text, as part of what is
    /// being typed.
    fn take_completion(&mut self) {
        let Some(completion) = self.completion.take() else {
            return;
        };
        let Some(entry) = completion.candidates.get(completion.chosen) else {
            return;
        };
        if let Some(insert) = entry.insert
            && self.insert_with_file(&insert, entry.from)
        {
            return;
        }
        let Some(editor) = &mut self.editor else {
            return;
        };
        let (text, cursor) = (editor.text(), editor.cursor());
        let typed = text
            .get(entry.from..cursor)
            .map_or(0, |typed| typed.chars().count());
        let (with, within) = match &entry.insert {
            // What stands by itself gets a paragraph of its own, where
            // it is put into the middle of one.
            Some(insert) => {
                let (before, behind) = crate::typst_text::around(text, entry.from, cursor);
                crate::typst_text::insert_text(insert, before, behind)
            }
            None => (entry.candidate.text.clone(), entry.candidate.cursor),
        };
        let press = editor.completed(typed, with, within);
        self.editor_key(press);
    }

    /// `K`: what Typst says the thing under the cursor is.
    pub(super) fn describe(&mut self) {
        if self.refer_describe() {
            return;
        }
        if self.describe_thing() {
            return;
        }
        let Some(editor) = &self.editor else {
            return;
        };
        let (source, cursor) = (editor.source().clone(), editor.cursor());
        self.project.set_source(source.clone());
        let world = self.project.snapshot();
        let document = self.whole.as_deref();
        match zetwerk_typst::describe_at(&world, document, &source, cursor) {
            Some(text) => self.tooltip = Some(text),
            None => self.notice("Typst has nothing to say about this"),
        }
    }

    /// `gd`: to where the name under the cursor is defined.
    pub(super) fn goto_definition(&mut self) {
        if self.refer_goto() {
            return;
        }
        let Some(editor) = &mut self.editor else {
            return;
        };
        let (source, cursor) = (editor.source().clone(), editor.cursor());
        self.project.set_source(source.clone());
        let world = self.project.snapshot();
        let document = self.whole.as_deref();
        match zetwerk_typst::definition_of(&world, document, &source, cursor) {
            Some((file, range)) if file == editor.file() => {
                editor.jump(range.start);
                self.follow_cursor();
            }
            // In another file of the document: that file is opened.
            Some((file, range)) if self.project.path_of(file).is_some() => {
                self.open_file(file, Some(range.start));
            }
            Some((file, _)) => {
                let path = file.vpath().get_without_slash().to_owned();
                self.notice(format!("defined in {path}, a file of a package"));
            }
            None => self.notice("not defined in a file: built in, or no name"),
        }
    }

    /// Opens the list of the document's headings (`go`), or of its
    /// labels.
    pub(super) fn pick(&mut self, labels: bool) {
        let Ok(outline) = self.outline() else {
            return;
        };
        let Some(text) = self.text() else {
            return;
        };
        let start_of = |line: usize| {
            text.split_inclusive('\n')
                .take(line.saturating_sub(1))
                .map(str::len)
                .sum()
        };
        let items: Vec<(String, Target)> = if labels {
            let listed = |(name, line): &(String, usize)| {
                (format!("<{name}>"), Target::Offset(start_of(*line)))
            };
            outline.labels.iter().map(listed).collect()
        } else {
            let listed = |heading: &super::agent::Heading| {
                let indent = "  ".repeat(heading.level.saturating_sub(1));
                let place = Target::Offset(start_of(heading.line));
                (format!("{indent}{}", heading.text), place)
            };
            outline.headings.iter().map(listed).collect()
        };
        // The one the cursor is in or behind comes up chosen.
        let cursor = self
            .editor
            .as_ref()
            .map_or(0, crate::editor::Editor::cursor);
        let behind =
            |(_, target): &(String, Target)| matches!(target, Target::Offset(at) if *at <= cursor);
        let chosen = items.iter().rposition(behind).unwrap_or(0);
        let title = if labels { "labels" } else { "headings" };
        self.open_picker(title, items, chosen);
    }

    /// Where a file is to be named (the cursor is in the empty name of
    /// an image, a bibliography, a file to include), puts up the files
    /// there are to choose from: nobody knows their paths by heart.
    pub(super) fn offer_files(&mut self) {
        let Some(editor) = &self.editor else {
            return;
        };
        let (text, cursor) = (editor.text(), editor.cursor());
        let (Some(before), Some(behind)) = (text.get(..cursor), text.get(cursor..)) else {
            return;
        };
        let wanted = FILE_CALLS
            .iter()
            .find(|(call, _)| before.ends_with(call) && behind.starts_with('"'));
        let Some((_, endings)) = wanted else {
            return;
        };
        let put = |file: String| Target::Put {
            within: file.len(),
            text: file,
            typed: 0,
        };
        let items: Vec<(String, Target)> = self
            .files_beside(endings)
            .into_iter()
            .map(|file| (file.clone(), put(file)))
            .collect();
        if items.is_empty() {
            self.notice("no such files beside the document yet: type its path");
            return;
        }
        self.open_picker("files", items, 0);
    }

    /// The files in and below the folder of the file being edited whose
    /// names end in one of `endings`, as paths from there: as a call in
    /// that file names them.
    pub(super) fn files_beside(&self, endings: &[&str]) -> Vec<String> {
        let Some(editor) = &self.editor else {
            return Vec::new();
        };
        let path = editor.path();
        let folder = match path.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder,
            _ => std::path::Path::new("."),
        };
        let own = path.file_name().map(|name| name.to_string_lossy());
        let mut files = files_below(folder, endings);
        files.retain(|file| Some(file.as_str()) != own.as_deref());
        files
    }

    /// The image files in and below the folder of the file being
    /// edited, as a call of `image` in that file names them.
    pub(super) fn images_beside(&self) -> Vec<String> {
        let images = FILE_CALLS
            .iter()
            .find(|(call, _)| call.starts_with("image"));
        images.map_or_else(Vec::new, |(_, endings)| self.files_beside(endings))
    }

    /// Where the thing of the insert menu at `entry` needs a file (a
    /// figure its image), puts up the files there are: the one chosen
    /// goes into the text with it, whole, and nothing before that.
    /// Returns whether it did.
    fn insert_with_file(&mut self, insert: &Insert, from: usize) -> bool {
        let Some(editor) = &self.editor else {
            return false;
        };
        let wanted = FILE_CALLS
            .iter()
            .find(|(call, _)| insert.body.contains(&format!("{call}|\"")));
        let Some((_, endings)) = wanted else {
            return false;
        };
        let (text, cursor) = (editor.text(), editor.cursor());
        let typed = text
            .get(from..cursor)
            .map_or(0, |typed| typed.chars().count());
        let (before, behind) = crate::typst_text::around(text, from, cursor);
        let (with, at) = crate::typst_text::insert_text(insert, before, behind);
        let rest = insert.body.split('|').nth(1).map_or(0, str::len);
        let items: Vec<(String, Target)> = self
            .files_beside(endings)
            .into_iter()
            .map(|file| {
                let mut text = with.clone();
                text.insert_str(at, &file);
                // On to what is to be written next: the caption.
                let named = at + file.len();
                let within = text[named..named + rest]
                    .find("[]")
                    .map_or(named + rest, |caption| named + caption + 1);
                let put = Target::Put {
                    text,
                    within,
                    typed,
                };
                (file, put)
            })
            .collect();
        if items.is_empty() {
            return false;
        }
        self.open_picker("files", items, 0);
        true
    }

    /// Puts up a list of places to choose from.
    pub(super) fn open_picker(
        &mut self,
        title: &'static str,
        items: Vec<(String, Target)>,
        chosen: usize,
    ) {
        if items.is_empty() {
            self.notice(format!("the document has no {title}"));
            return;
        }
        self.picker = Some(Picker {
            navigating: self.layer_open(),
            caret: super::filter::Caret::default(),
            hints: false,
            count: None,
            title,
            shown: (0..items.len()).collect(),
            items,
            query: String::new(),
            chosen,
            back: None,
            free: None,
            accepts: None,
            offered: false,
        });
    }

    /// Puts up a list that came of another: Escape runs `back`, which
    /// leads there again. With `free`, what is typed may be none of the
    /// items: it is handed to that command, put behind it.
    /// What the list that is up is called, if one is.
    pub(super) fn picker_title(&self) -> Option<&'static str> {
        self.picker.as_ref().map(Picker::title)
    }

    /// Puts `items` in the place of those of the list that is up, as it
    /// stands: narrowed by what was typed, with the same one chosen where
    /// it is still there. For a list that follows what it lists.
    pub(super) fn replace_picker_items(&mut self, items: Vec<(String, Target)>) {
        let Some(picker) = &mut self.picker else {
            return;
        };
        if items.is_empty() {
            return;
        }
        let chosen = picker.chosen;
        picker.items = items;
        picker.offered = false;
        if picker.query.is_empty() {
            picker.shown = (0..picker.items.len()).collect();
            picker.chosen = chosen.min(picker.items.len() - 1);
        } else {
            picker.narrow();
        }
    }

    pub(super) fn open_picker_for(
        &mut self,
        title: &'static str,
        items: Vec<(String, Target)>,
        chosen: usize,
        back: String,
        free: Option<String>,
    ) {
        self.open_picker(title, items, chosen);
        if let Some(picker) = &mut self.picker {
            picker.back = Some(back);
            picker.free = free;
        }
    }

    /// Makes only what `accepts` be offered as typed in the list that is
    /// up: what it refuses is not offered as itself, and the items like
    /// it come first.
    pub(super) fn picker_accepts(&mut self, accepts: impl Fn(&str) -> bool + Send + 'static) {
        if let Some(picker) = &mut self.picker {
            picker.accepts = Some(Box::new(accepts));
        }
    }

    /// Makes Escape take the list that is up away, and not lead back to
    /// another: it was put up by itself.
    pub(super) fn picker_by_itself(&mut self) {
        if let Some(picker) = &mut self.picker {
            picker.back = None;
        }
    }

    fn picker_key(&mut self, press: KeyPress) {
        let in_layer = self.layer_open();
        let capacity = self.list_capacity();
        let Some(picker) = &mut self.picker else {
            return;
        };
        let Some(press) = picker.navigation_key(press, in_layer, capacity) else {
            return;
        };
        let count = picker.shown.len().max(1);
        match (press.key, press.ctrl) {
            (Key::Escape, _) | (Key::Char('c' | '['), true) => {
                let back = picker.back.take();
                self.picker = None;
                if let Some(back) = back {
                    self.execute(&back);
                }
                self.layer_return(true);
            }
            (Key::Enter, _) => {
                let chosen = picker.shown.get(picker.chosen);
                let target = chosen.map(|item| picker.items[*item].1.clone());
                // What was typed, where it is none of what is listed.
                let typed = picker
                    .free
                    .as_ref()
                    .filter(|_| !picker.query.is_empty())
                    .filter(|_| matches!(target, None | Some(Target::Nothing)))
                    .map(|command| format!("{command}{}", picker.query));
                if typed.is_none() && target.is_none() {
                    // Nothing is chosen: the list stays, for another try.
                    return;
                }
                let picker_insert = picker.title == "Insert";
                self.picker = None;
                if let Some(typed) = typed {
                    return self.execute(&typed);
                }
                if picker_insert && matches!(target, Some(Target::Put { .. })) {
                    self.editor_key(KeyPress::plain(Key::Char('i')));
                }
                match (target, &mut self.editor) {
                    (Some(Target::Choose(row)), _) => self.open_setting(row),
                    (Some(Target::Set { row, value, told }), _) => {
                        self.apply_setting(row, &value, &told);
                    }
                    (Some(Target::Offset(at)), Some(editor)) => {
                        editor.jump(at);
                        self.follow_cursor();
                    }
                    (Some(Target::File(path)), _) => self.open_path(&path, false),
                    (Some(Target::Command(command)), _) => self.execute(&command),
                    (Some(Target::Ask(command)), _) => {
                        for c in format!(":{command}").chars() {
                            self.editor_key(KeyPress::plain(Key::Char(c)));
                        }
                    }
                    (
                        Some(Target::Put {
                            text,
                            within,
                            typed,
                        }),
                        Some(editor),
                    ) => {
                        let press = editor.completed(typed, text, within);
                        self.editor_key(press);
                    }
                    _ => {}
                }
            }
            (Key::Down, _) | (Key::Char('n'), true) => {
                picker.chosen = (picker.chosen + 1) % count;
            }
            (Key::Up, _) | (Key::Char('p'), true) => {
                picker.chosen = (picker.chosen + count - 1) % count;
            }
            _ if !picker.navigating && picker.caret.edit(&mut picker.query, press) => {
                picker.narrow();
            }
            _ => {}
        }
    }

    fn list_capacity(&self) -> usize {
        (((self.layer_height() - t::PANE_HEAD - 2.0 * t::ROW) / t::ROW) as usize)
            .clamp(1, LIST_ROWS)
    }

    pub(super) fn picker_rows(&self) -> Option<super::interaction::Rows> {
        let picker = self.picker.as_ref()?;
        let capacity = self.list_capacity();
        let first = picker.first(capacity);
        Some((
            picker.title,
            1,
            picker.shown.len().min(capacity),
            picker.chosen.saturating_sub(first),
            self.pane_width(),
            t::ROW,
            !picker.navigating,
        ))
    }

    pub(super) fn picker_label(&self, index: usize) -> Option<String> {
        let picker = self.picker.as_ref()?;
        let item = *picker
            .shown
            .get(picker.first(self.list_capacity()) + index)?;
        let name = picker.items.get(item)?.0.replace('\t', " · ");
        (name.chars().count() as f64 * 7.0 > self.pane_width() - 16.0).then(|| cut(&name, 75))
    }

    /// The lists and explanations on screen, over everything else.
    pub(super) fn assist_panels(&mut self, scene: &mut Scene, has: &dyn Fn(TextureId) -> bool) {
        let (width, height) = (f64::from(self.window.0), f64::from(self.window.1));
        let margin = super::PANEL_MARGIN * self.scale;
        let bottom = height - f64::from(self.status_height()) - margin;
        self.pointer.forget_lists();
        // Under the cursor's line; above it where there is no room.
        // Under the cursor's line; or, where there is no room, above
        // what is being typed, not over it.
        let anchor = match (self.caret_at, self.cursor_at) {
            (Some(caret), Some(site)) => Some((caret.0, site.1.min(caret.1), caret.2)),
            (caret, site) => caret.or(site),
        };
        let near = move |size: (f64, f64)| {
            let within = (margin, margin, width - margin, bottom);
            super::lens_place(anchor, size, within, 2.0)
        };
        let rows_max = self.list_capacity();
        if let Some(completion) = self.completion.as_ref().filter(|_| self.lists_completion()) {
            let first = completion
                .chosen
                .saturating_sub(rows_max / 2)
                .min(completion.candidates.len().saturating_sub(rows_max));
            let rows: Vec<(String, String)> = completion
                .candidates
                .iter()
                .skip(first)
                .take(rows_max)
                .map(|entry| {
                    let candidate = &entry.candidate;
                    let plain = || (cut(&candidate.label, 40), candidate.kind.to_owned());
                    self.refer_row(candidate).unwrap_or_else(plain)
                })
                .collect();
            let detail = completion
                .candidates
                .get(completion.chosen)
                .and_then(|entry| entry.candidate.detail.as_deref())
                .map(|detail| cut(detail, 70));
            let markup = chrome::list_markup(
                None,
                &rows,
                completion.chosen - first,
                detail.as_deref(),
                self.pane_width().min(t::PANEL_SEARCH),
            );
            self.panel(scene, has, &markup, near);
            self.pointer.listed(false, first, rows.len(), 0);
        }
        if let Some(text) = &self.tooltip {
            let mut lines: Vec<String> = text
                .lines()
                .take(TOOLTIP_LINES)
                .map(|line| cut(line, TOOLTIP_COLUMNS))
                .collect();
            if text.lines().count() > lines.len() {
                lines.push("…".to_owned());
            }
            let markup = chrome::text_markup(&lines);
            self.panel(scene, has, &markup, near);
        }
        if let Some(picker) = &self.picker {
            let first = picker.first(rows_max);
            let rows: Vec<(String, String)> = picker
                .shown
                .iter()
                .skip(first)
                .take(rows_max)
                .map(|item| columns(&picker.items[*item].0))
                .collect();
            let title = picker.heading(&self.composed_inline());
            let chosen = if self.separate_band() {
                usize::MAX
            } else {
                picker.chosen.saturating_sub(first)
            };
            let detail = self.help_detail();
            let markup = chrome::list_markup(
                Some((picker.title, &title)),
                &rows,
                chosen,
                detail.as_deref(),
                self.pane_width(),
            );
            self.card(scene, has, &markup);
            self.pointer.listed(true, first, rows.len(), 1);
        }
    }

    /// Takes entry `index` of a list on screen, as the keys that go to
    /// it and take it do, for the pointer: of the list of places to go
    /// if `places`, else of the list of what could be typed.
    pub(super) fn take_listed(&mut self, places: bool, index: usize) {
        if places {
            let Some(picker) = &mut self.picker else {
                return;
            };
            if index < picker.shown.len() {
                picker.chosen = index;
                self.picker_key(KeyPress::plain(Key::Enter));
                self.layer_return(false);
            }
        } else if let Some(completion) = &mut self.completion
            && index < completion.candidates.len()
        {
            completion.chosen = index;
            self.take_completion();
        }
    }

    /// Whether keys are for a list of places and not for the text.
    #[must_use]
    pub fn is_picking(&self) -> bool {
        self.picker.is_some()
    }

    /// Chooses the entry `by` entries down the list of places (up where
    /// it is less than none), as a wheel does: at either end it stays,
    /// where the arrows go round. Returns whether another was chosen.
    pub(super) fn picker_wheel(&mut self, by: isize) -> bool {
        let Some(picker) = &mut self.picker else {
            return false;
        };
        let last = picker.shown.len().saturating_sub(1);
        let chosen = picker.chosen.saturating_add_signed(by).min(last);
        let moved = chosen != picker.chosen;
        picker.chosen = chosen;
        moved
    }
}

impl Picker {
    fn first(&self, capacity: usize) -> usize {
        self.chosen
            .saturating_sub(capacity / 2)
            .min(self.shown.len().saturating_sub(capacity))
    }

    fn heading(&self, composed: &str) -> String {
        let mut letters = self.title.chars();
        let name = format!(
            "{}{}",
            letters.next().unwrap_or_default().to_uppercase(),
            letters.as_str()
        );
        if !self.navigating {
            return format!("{name}   /{}", self.caret.display(&self.query, composed));
        }
        let query = if self.query.is_empty() {
            String::new()
        } else {
            format!("   /{}", self.query)
        };
        let keys = if self.hints {
            " · j k move · / filter · Enter open · Esc back"
        } else {
            ""
        };
        format!("{name}{query} · {}{keys}", self.shown.len())
    }

    /// The layer navigates by default. Direct commands start in search.
    fn navigation_key(
        &mut self,
        press: KeyPress,
        in_layer: bool,
        capacity: usize,
    ) -> Option<KeyPress> {
        if !self.navigating {
            if in_layer && press.key == Key::Escape {
                self.navigating = true;
                return None;
            }
            return Some(press);
        }
        if press.ctrl {
            return Some(press);
        }
        let last = self.shown.len().saturating_sub(1);
        let (from, by) = self.count.take().unwrap_or((self.chosen, 1));
        match press.key {
            Key::Char('j' | '.' | '}') | Key::Down | Key::Tab => {
                self.chosen = (from + by) % (last + 1);
            }
            Key::Char('k' | ',' | '{') | Key::Up | Key::BackTab => {
                self.chosen = (from + last + 1 - by % (last + 1)) % (last + 1);
            }
            Key::Char('g') | Key::Home => self.chosen = 0,
            Key::Char('G') | Key::End => self.chosen = last,
            Key::Char(c @ '1'..='9') => {
                let number = c as usize - '0' as usize;
                self.count = Some((self.chosen, number));
                if number <= capacity {
                    self.chosen = (self.first(capacity) + number - 1).min(last);
                }
            }
            Key::Char('h') | Key::Left => return Some(KeyPress::plain(Key::Escape)),
            Key::Char('l' | 'o') | Key::Right => return Some(KeyPress::plain(Key::Enter)),
            Key::Char('/' | 'i') => self.navigating = false,
            Key::Char('?') => self.hints = !self.hints,
            Key::Char(_) => {}
            _ => return Some(press),
        }
        None
    }

    /// Narrows the list to what the query is found in, best first.
    /// Where the list takes what is typed, and that is none of its items
    /// exactly, it is offered as itself first: an item that is only like
    /// it is not what was typed ("no" is not "none").
    fn narrow(&mut self) {
        if self.offered {
            self.items.pop();
            self.offered = false;
        }
        let mut ranked: Vec<(i32, usize)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, (label, _))| Some((score(label, &self.query)?, index)))
            .collect();
        ranked.sort_by_key(|(score, index)| (std::cmp::Reverse(*score), *index));
        self.shown = ranked.into_iter().map(|(_, index)| index).collect();
        self.chosen = 0;
        let Some(command) = &self.free else {
            return;
        };
        let typed = self.query.trim();
        let listed = self.items.iter().any(|(label, _)| {
            let name = label.split('\t').next().unwrap_or(label);
            name == typed || name.split("  ").next() == Some(typed)
        });
        let fits = self.accepts.as_ref().is_none_or(|accepts| accepts(typed));
        if !typed.is_empty() && !listed && fits {
            let take = Target::Command(format!("{command}{typed}"));
            self.items
                .push((format!("use \u{201c}{typed}\u{201d}"), take));
            self.offered = true;
            self.shown.insert(0, self.items.len() - 1);
        }
    }

    /// What the list is called.
    pub(super) fn title(&self) -> &'static str {
        self.title
    }

    /// What the chosen entry is listed as, if one is chosen.
    pub(super) fn chosen_label(&self) -> Option<&str> {
        let item = *self.shown.get(self.chosen)?;
        self.items.get(item).map(|(label, _)| label.as_str())
    }

    /// Where the chosen entry leads, if one is chosen.
    pub(super) fn chosen(&self) -> Option<&Target> {
        let item = *self.shown.get(self.chosen)?;
        self.items.get(item).map(|(_, target)| target)
    }

    /// The title, what is listed as the query leaves it (best first),
    /// and which of that is chosen.
    #[cfg(test)]
    pub(super) fn listing(&self) -> (&'static str, Vec<&str>, usize) {
        let shown = self.shown.iter().map(|item| self.items[*item].0.as_str());
        (self.title, shown.collect(), self.chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_found_in_order_and_ranked() {
        assert!(score("Introduction", "intro").is_some());
        assert!(score("Introduction", "itn").is_some());
        assert_eq!(score("Introduction", "x"), None);
        assert_eq!(score("Introduction", "ooo"), None);
        assert_eq!(score("Proof", "fp"), None);
        // The start of a word and letters in a row count for more.
        assert!(score("Main result", "res") > score("Preserved", "res"));
        assert!(score("Proof", "pro") > score("Approximation", "pro"));
        assert!(score("anything", "").is_some());
    }

    #[test]
    fn what_is_said_of_an_item_is_cut_only_where_the_row_is_full() {
        let report = "report\ttitle page, contents, chapters, bibliography";
        assert_eq!(
            columns(report).1,
            "title page, contents, chapters, bibliography"
        );
        let long = format!("{}\t{}", "n".repeat(80), "w".repeat(80));
        let (name, now) = columns(&long);
        assert_eq!((name.chars().count(), now.chars().count()), (71, 41));
    }
}
