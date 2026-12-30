//! One caret and set of editing keys for the searches in lists and settings.
use crate::keys::{Key, KeyPress};

#[derive(Default)]
pub(super) struct Caret(usize);

impl Caret {
    pub fn edit(&mut self, query: &mut String, press: KeyPress) -> bool {
        let at = self.0.min(query.len());
        let left = query[..at].char_indices().next_back().map_or(0, |(i, _)| i);
        let right = query[at..].chars().next().map_or(at, |c| at + c.len_utf8());
        self.0 = match (press.key, press.ctrl) {
            (Key::Home, _) | (Key::Char('a'), true) => 0,
            (Key::End, _) | (Key::Char('e'), true) => query.len(),
            (Key::Left, _) => left,
            (Key::Right, _) => right,
            (Key::Char('u'), true) => {
                query.drain(..at);
                0
            }
            (Key::Char('w'), true) => {
                let start = query[..at]
                    .trim_end()
                    .trim_end_matches(|c: char| !c.is_whitespace())
                    .len();
                query.drain(start..at);
                start
            }
            (Key::Backspace, _) => {
                query.drain(left..at);
                left
            }
            (Key::Delete, _) => {
                query.drain(at..right);
                at
            }
            (Key::Char(c), false) => {
                query.insert(at, c);
                at + c.len_utf8()
            }
            _ => return false,
        };
        true
    }
    pub fn display(&self, query: &str, preedit: &str) -> String {
        let (before, after) = query.split_at(self.0.min(query.len()));
        format!("{before}{preedit}│{after}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn word_and_line_edits_keep_the_suffix() {
        let mut query = String::new();
        let mut caret = Caret::default();
        for c in "green café!".chars() {
            caret.edit(&mut query, KeyPress::plain(Key::Char(c)));
        }
        caret.edit(&mut query, KeyPress::plain(Key::Left));
        for (c, want) in [('w', "green │!"), ('u', "│!"), ('e', "!│"), ('a', "│!")] {
            let mut k = KeyPress::plain(Key::Char(c));
            k.ctrl = true;
            caret.edit(&mut query, k);
            assert_eq!(caret.display(&query, ""), want);
        }
    }
}
