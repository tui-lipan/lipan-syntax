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

#[test]
fn nested_tsx_expressions_restore_the_enclosing_javascript() {
    let source = "const card = <Panel.Widget item={{id: 42}} title=\"猫\">\n<Text>{`hi ${user.name}`}</Text>\n{ok && <Icon/>}</Panel.Widget>; const end = a < b;";
    let output = spans(Language::Tsx, source);
    for expected in [
        (Kind::Tag, "<Panel.Widget"),
        (Kind::Attribute, "item"),
        (Kind::Number, "42"),
        (Kind::Tag, "<Text"),
        (Kind::Property, "name"),
        (Kind::Tag, "<Icon"),
        (Kind::Tag, "</Panel.Widget"),
        (Kind::Operator, "<"),
    ] {
        assert!(output.contains(&expected), "{expected:?} {output:?}");
    }
    assert_eq!(
        output
            .iter()
            .filter(|t| t.0 == Kind::Keyword && t.1 == "const")
            .count(),
        2
    );
}

#[test]
fn component_dialects_use_script_attributes_and_interpolation_expressions() {
    for (lang, template) in [
        (Language::Vue, "<p>{{ user.name }}</p>"),
        (Language::Svelte, "<p title={user.name}>{user.name}</p>"),
    ] {
        let source = format!(
            "<script lang=\"ts\">interface Props {{ count: number }}</script>\n{template}\n<style lang=\"scss\">$color: #fff;</style>"
        );
        let output = spans(lang, &source);
        for expected in [
            (Kind::Keyword, "interface"),
            (Kind::Type, "Props"),
            (Kind::Property, "name"),
            (Kind::Variable, "$color"),
            (Kind::Constant, "#fff"),
        ] {
            assert!(
                output.contains(&expected),
                "{lang:?} {expected:?} {output:?}"
            );
        }
    }
}

#[test]
fn sql_queries_and_nested_templates_resume_at_their_delimiters() {
    let output = spans(
        Language::Markdown,
        "~~~ts\nconst q = sql`SELECT name FROM customers\n WHERE id = ${lookup(`id-${session.id}`)} LIMIT 5`;\nconst end = 0;\n~~~",
    );
    for expected in [
        (Kind::Keyword, "SELECT"),
        (Kind::Keyword, "WHERE"),
        (Kind::Function, "lookup"),
        (Kind::Property, "id"),
        (Kind::Keyword, "LIMIT"),
        (Kind::Variable, "end"),
    ] {
        assert!(output.contains(&expected), "{expected:?} {output:?}");
    }
}

#[test]
fn interpolation_returns_to_a_suspended_sql_literal() {
    let output = spans(
        Language::TypeScript,
        "sql`SELECT 'name = ${id}' FROM records`",
    );
    assert!(output.contains(&(Kind::Variable, "id")));
    assert!(output.contains(&(Kind::Keyword, "FROM")));
}

#[test]
fn nesting_saturation_recovers_after_a_markdown_fence() {
    let source = format!(
        "~~~tsx\n{}\n~~~\n# After",
        "<Foo attr={{a: sql`SELECT ${".repeat(8192)
    );
    assert_eq!(
        spans(Language::Markdown, &source).last(),
        Some(&(Kind::Heading, "# After"))
    );
}
