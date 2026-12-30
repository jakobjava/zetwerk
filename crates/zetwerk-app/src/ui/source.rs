//! Colour the visible part of the editor's existing syntax tree. A visible
//! row can start or end inside a token, including a multi-line comment.
use super::tokens as t;
use crate::chrome::RowText;
use crate::editor;
use std::ops::Range;
use typst::syntax::{LinkedNode, Side, Source, Tag, highlight};

pub fn row(source: &Source, range: Range<usize>) -> RowText {
    let root = LinkedNode::new(source.root());
    let mut at = range.start;
    let mut text = String::new();
    let mut spans = Vec::new();
    while at < range.end {
        let leaf = root.leaf_at(at, Side::After);
        let end = leaf
            .as_ref()
            .map_or(range.end, |n| n.range().end.min(range.end));
        let end = if end > at { end } else { range.end };
        let colour = match leaf.as_ref().and_then(highlight) {
            Some(Tag::Keyword) => t::BLUE_WORDS,
            Some(Tag::Function | Tag::Link) => t::PURPLE_WORDS,
            Some(Tag::String) => t::GREEN,
            Some(Tag::Number) => t::YELLOW,
            Some(Tag::Comment) => t::QUIET,
            Some(Tag::Error) => t::RED_WORDS,
            _ => t::TEXT,
        };
        let start = text.len();
        for c in source.text()[at..end].chars() {
            if c == '\t' {
                text.extend(std::iter::repeat_n(' ', editor::TAB_CELLS));
            } else {
                text.push(c);
            }
        }
        if colour != t::TEXT {
            spans.push((start..text.len(), colour));
        }
        at = end;
    }
    RowText {
        text,
        dim: false,
        spans,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_source_keeps_colours_and_spaces() {
        let source = Source::detached("#let n = 12\t// hello");
        let body = row(&source, 1..source.text().len() - 2);
        let runs: Vec<_> = body
            .spans
            .iter()
            .map(|(r, ink)| (&body.text[r.clone()], *ink))
            .collect();
        assert_eq!(
            runs,
            [
                ("let", t::BLUE_WORDS),
                ("12", t::YELLOW),
                ("// hel", t::QUIET)
            ]
        );
        assert!(!body.text.contains('\t'));
    }
}
