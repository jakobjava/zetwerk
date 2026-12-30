//! Small specimens for the Insert and Styles lists. Only our static
//! templates may contribute markup. Font names are always string literals.
use super::tokens as t;
use crate::chrome::typst_string;
use crate::style_text::{STYLES, Typed};

pub fn specimen(list: &str, name: &str, value: &str) -> Option<String> {
    if list == "Insert" {
        return insert(name).map(str::to_owned);
    }
    let (property, choice) = if list == "styles" {
        (name, value)
    } else {
        (list, name)
    };
    let style = STYLES.iter().find(|style| style.name == property)?;
    let preset = style
        .choices
        .iter()
        .find(|(label, _)| *label == choice)
        .map(|(_, code)| *code);
    match style.typed {
        Typed::Colour => Some(format!(
            r#"rect(width: 38pt, height: 15pt, radius: 4pt, fill: {}, stroke: 1pt + rgb("{edge}"))"#,
            preset?,
            edge = t::EDGE
        )),
        Typed::Font | Typed::MathFont if choice != "as Typst does it" => {
            Some(format!(r#"text(font: {}, "Aa 123")"#, typst_string(choice)))
        }
        Typed::Length(_) if style.name.ends_with(": size") => {
            Some(format!(r#"text(size: calc.min(21pt, {}), "Aa")"#, preset?))
        }
        Typed::No if style.name.ends_with(": weight") => {
            Some(format!(r#"text(weight: {}, "Aa")"#, preset?))
        }
        _ if list == "styles" && style.name.starts_with("heading") => {
            let size = match style.name.split_once(':')?.0 {
                "heading 1" => 18,
                "heading 2" => 16,
                _ => 14,
            };
            Some(format!(r#"text(size: {size}pt, weight: 700, "Aa")"#))
        }
        _ => None,
    }
}

fn insert(name: &str) -> Option<&'static str> {
    Some(match name {
        "equation" => "[$a^2 + b^2 = c^2$]",
        "numbered equation" => "[$a^2 + b^2 = c^2$ #h(8pt) (1)]",
        "inline equation" => "[where $x > 0$]",
        "figure" => "[#rect(width: 24pt, height: 14pt, fill: gray, stroke: none) Figure 1]",
        "table" => {
            "table(columns: (14pt,14pt), rows: (8pt,8pt), inset: 0pt, stroke: 1pt + gray, [],[],[],[])"
        }
        "image" => {
            "rect(width: 32pt, height: 18pt, fill: gradient.linear(gray, white), stroke: none)"
        }
        "heading" => "text(size: 18pt, weight: 700)[Heading]",
        "subheading" => "text(size: 16pt, weight: 700)[Heading]",
        "subsubheading" => "text(weight: 700)[Heading]",
        "list" => "[• Item]",
        "numbered list" => "[1. Item]",
        "terms" => "[*Term* — definition]",
        "footnote" => "[Note#super[1]]",
        "link" => "underline[Link]",
        "reference" => "[Section 2]",
        "label" => "text(\"<label>\")",
        "citation" => "text(\"[1]\")",
        "code" => "raw(\"let n = 2\")",
        "quote" => "[“Quotation”]",
        "rule" => "rect(width: 62pt, height: 1pt, fill: gray, stroke: none)",
        "bold" => "strong[Word]",
        "emphasis" => "emph[Word]",
        "underline" => "underline[Word]",
        "strikethrough" => "strike[Word]",
        "highlight" => "highlight(text(fill: black)[Word])",
        "superscript" => "[x#super[2]]",
        "subscript" => "[x#sub[2]]",
        "small capitals" => "smallcaps[Word]",
        _ => return None,
    })
}
