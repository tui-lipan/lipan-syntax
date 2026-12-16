use lipan_syntax::{Kind, Language, highlight};

fn spans(language: Language, text: &str) -> Vec<(Kind, &str)> {
    let mut spans = Vec::new();
    highlight(language, text, |token| {
        spans.push((token.kind, &text[token.range]));
    });
    spans
}

#[test]
fn stray_openers_do_not_hide_later_markdown() {
    let text = "[plain] *unfinished **bold** and `code` [broken]( [label](path)";
    assert_eq!(
        spans(Language::Markdown, text),
        [
            (Kind::Emphasis, "**bold**"),
            (Kind::Code, "`code`"),
            (Kind::Link, "[label](path)"),
        ]
    );
}

#[test]
fn closing_markers_respect_escapes_run_width_and_balanced_destinations() {
    let text = r"\*plain\* *猫 \* café* ``a ` b`` [a\]b](a(b)c\)d)";
    assert_eq!(
        spans(Language::Markdown, text),
        [
            (Kind::Emphasis, r"*猫 \* café*"),
            (Kind::Code, "``a ` b``"),
            (Kind::Link, r"[a\]b](a(b)c\)d)"),
        ]
    );
}

#[test]
fn comparisons_and_incomplete_tags_do_not_capture_following_markup() {
    let text = "<p>1 < 3 and a<2</p>\n<unfinished id=x<em title='a<b'>ok</em>";
    assert_eq!(
        spans(Language::Html, text),
        [
            (Kind::Tag, "<p"),
            (Kind::Tag, ">"),
            (Kind::Tag, "</p"),
            (Kind::Tag, ">"),
            (Kind::Tag, "<unfinished"),
            (Kind::Attribute, "id"),
            (Kind::Operator, "="),
            (Kind::Attribute, "x"),
            (Kind::Tag, "<em"),
            (Kind::Attribute, "title"),
            (Kind::Operator, "="),
            (Kind::String, "'a<b'"),
            (Kind::Tag, ">"),
            (Kind::Tag, "</em"),
            (Kind::Tag, ">"),
        ]
    );
}
