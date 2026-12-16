use lipan_syntax::{Document, Language, Stream, Token, highlight};

fn tokens(language: Language, text: &str) -> Vec<Token> {
    let mut result = Vec::new();
    let mut last = 0;
    highlight(language, text, |token| {
        assert!(token.range.start >= last && !token.range.is_empty());
        assert!(
            text.get(token.range.clone()).is_some(),
            "{text:?} {token:?}"
        );
        last = token.range.end;
        result.push(token);
    });
    result
}

#[test]
fn streaming_survives_every_utf8_split() {
    for (lang, text) in [
        (
            Language::Markdown,
            "# voilà\r\n```rust\n/* open\na */ let π = 3;\n```\n**end**",
        ),
        (
            Language::Html,
            "<script type=\"text/javascript\">\nlet c = `🎹 ${n + 1}`;\n</script>",
        ),
        (
            Language::Vue,
            "<script lang=\"ts\">const n=sql`SELECT '🧽'\n WHERE p=${x}`;</script>{{n.x}}",
        ),
        (
            Language::Tsx,
            "<Panel color={c}>\r\n{items.map(i=><Item name={i.name}/>)}\n</Panel>",
        ),
        (Language::Rust, "let s = r##\"☃\n\"#\n\"##; // hi\r\n"),
    ] {
        let expected = tokens(lang, text);
        for i in text.char_indices().map(|(i, _)| i).chain([text.len()]) {
            let mut s = Stream::new(lang);
            let mut got = Vec::new();
            s.push(&text[..i], |t| got.push(t));
            let mut provisional = got.clone();
            s.preview(|t| provisional.push(t));
            assert_eq!(tokens(lang, &text[..i]), provisional);
            s.push(&text[i..], |t| got.push(t));
            s.finish(|t| got.push(t));
            assert_eq!(got, expected);
        }
    }
}

#[test]
fn relexes_until_state_converges() {
    let mut doc = Document::new(Language::Rust, "first\nopen\ninside\n*/\nlast");
    let edit = doc.update("first\n/* open\ninside\n*/\nlast");
    assert_eq!(edit.old, 1..4);
    assert_eq!(edit.new, 1..4);
    let change = doc.update("first\n/* open\ninside\nmore\n*/\nlast");
    assert_eq!(change.old, 3..3);
    assert_eq!(change.new, 3..4);
    let mut seen = false;
    doc.highlight(3..4, |row, t| {
        assert_eq!(row, 3);
        assert_eq!(t.kind, lipan_syntax::Kind::Comment);
        assert_eq!(&doc.source()[t.range], "more");
        seen = true;
    });
    assert!(seen);
}

#[test]
fn incremental_viewports_match_fresh_highlighting_after_arbitrary_edits() {
    let pieces = [
        "",
        "\n",
        "\r\n",
        "cat",
        "\n\n",
        "π",
        "🎶",
        "/*",
        "*/",
        "//",
        "'",
        "\"",
        "r#\"",
        "`",
        "${",
        "}",
        "---\n",
        "\n```js\n",
        "\n```\n",
        "--[=[",
        "<script>",
        "</script>",
        "<!---->",
        "#x",
        "<a href=\"",
        "\n*",
        "\\",
        "😊",
        "a b",
        "sql`SELECT ",
        "<Panel a={{",
        "}}>",
        "</Panel>",
        "<script lang='tsx'>",
        "~~~vue",
        "\n{{",
        "}}",
        "fn f<",
        ">>(",
        "Parameter,",
        "/* a",
        "\n)}",
        "<style>",
        "</style>",
        ";",
        "/>",
        "\"#",
    ];
    let mut seed = 21_u64;
    let mut sample = |n| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize % n
    };
    for &lang in Language::ALL {
        let mut text = String::new();
        let mut doc = Document::new(lang, "");
        let mut cache = vec![String::new()];
        for _ in 0..180 {
            let at = sample(text.chars().count() + 1);
            let start = text.char_indices().nth(at).map_or(text.len(), |x| x.0);
            let end = text
                .char_indices()
                .nth(at + sample(3))
                .map_or(text.len(), |x| x.0);
            text.replace_range(start..end, pieces[sample(pieces.len())]);
            let change = doc.update(text.as_str());
            cache.splice(
                change.old,
                change.new.map(|i| doc.line(i).unwrap().to_string()),
            );
            assert_eq!(cache.join("\n"), text);
            assert_eq!(doc.line_count(), text.split('\n').count());
            let mut viewport = Vec::new();
            for row in 0..doc.line_count() {
                doc.highlight(row..row + 1, |_, t| viewport.push(t));
            }
            assert_eq!(viewport, tokens(lang, &text), "{lang:?} {text:?}");
        }
    }
}
