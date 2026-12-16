use lipan_syntax::{Kind, Kind::*, Language, Language::*, highlight};

fn spans(language: Language, source: &str) -> Vec<(Kind, &str)> {
    let mut output = vec![];
    highlight(language, source, |t| {
        output.push((t.kind, &source[t.range]))
    });
    output
}

#[test]
fn rust_roles_preserve_unicode_boundaries_and_literal_contents() {
    let rust = "/* /* */ end */ fn greet(name: &str) { let\u{a0}π = r#\"//\"#; }";
    let parts = spans(Rust, rust);
    for role in [
        (Comment, "/* /* */ end */"),
        (Keyword, "fn"),
        (Function, "greet"),
        (Parameter, "name"),
        (Keyword, "let"),
        (Variable, "π"),
        (String, "r#\"//\"#"),
    ] {
        assert!(parts.contains(&role), "{role:?} missing in {parts:?}");
    }
    let esc = spans(Rust, r#""\x41\u{1F600}""#);
    assert_eq!(
        esc,
        [
            (String, "\""),
            (Escape, r"\x41"),
            (Escape, r"\u{1F600}"),
            (String, "\"")
        ]
    );
}

#[test]
fn distinguishes_quoted_keys_and_raw_strings() {
    assert_eq!(
        spans(Json, r#"{"key": "\u0041"}"#),
        [
            (Punctuation, "{"),
            (Property, "\"key\""),
            (Punctuation, ":"),
            (String, "\""),
            (Escape, "\\u0041"),
            (String, "\""),
            (Punctuation, "}")
        ]
    );
    assert_eq!(spans(Python, r#"r"\d+\"[]""#), [(String, r#"r"\d+\"[]""#)]);
    assert!(spans(Toml, "'name' = 0xff").contains(&(Property, "'name'")));
    assert!(spans(Yaml, "some-key: true").contains(&(Property, "some-key")));
    assert!(spans(Css, "a { font-size: 15px; }").contains(&(Property, "font-size")));
    assert!(spans(Sql, "SELECT 'can''t'").contains(&(String, "'can''t'")));
}

#[test]
fn javascript_distinguishes_regex_from_division() {
    let parts = spans(
        JavaScript,
        "function (param) { return `a ${/[/]/u.test(param)} ${/ok/}`; } a / b",
    );
    for token in [
        (Parameter, "param"),
        (Regex, "/[/]/u"),
        (Regex, "/ok/"),
        (Operator, "/"),
    ] {
        assert!(parts.contains(&token), "{token:?} missing in {parts:?}");
    }
    let input = "/[".repeat(65536);
    let mut count = 0;
    highlight(JavaScript, &input, |_| count += 1);
    assert_eq!(count, input.len());
}

#[test]
fn markup_switches_scanners_at_language_boundaries() {
    let parts = spans(Markdown, "~~~ts\nconst π = 42;\n~~~\n# Next");
    assert!(parts.contains(&(Keyword, "const")));
    assert!(parts.contains(&(Heading, "# Next")));
    let parts = spans(
        Html,
        "<script>let n = 0;</script><style>a { color: #fff }</style>",
    );
    assert!(parts.contains(&(Keyword, "let")));
    assert!(parts.contains(&(Constant, "#fff")));
    assert_eq!(
        spans(Diff, "@@ -1 +1 @@\n-旧\n+新"),
        [
            (Heading, "@@ -1 +1 @@"),
            (Deleted, "-旧"),
            (Inserted, "+新")
        ]
    );
}

#[test]
fn only_the_first_nonspace_hash_starts_a_cpp_directive() {
    let source = format!("{}#define {}", " ".repeat(32768), "#".repeat(32768));
    let tokens = spans(Cpp, &source);
    assert_eq!(tokens[0], (Directive, "#define"));
    assert_eq!(tokens.iter().filter(|(k, _)| *k == Directive).count(), 1);
}

#[test]
fn generic_and_multiline_signatures_retain_parameter_context() {
    let source = "pub fn map_values<T: Into<Vec<u8>>>(\nmut values: HashMap<K, V>,\napply: fn(K, V) -> T,\n) { apply(k, v); }";
    let parts = spans(Rust, source);
    let params: Vec<_> = parts
        .iter()
        .filter(|(k, _)| *k == Parameter)
        .map(|p| p.1)
        .collect();
    assert_eq!(params, ["values", "apply"]);
    assert!(parts.contains(&(Function, "map_values")));
    assert!(parts.contains(&(Function, "apply")));
    let params: Vec<_> = spans(
        TypeScript,
        "function show<T>(\nfoo: Map<K,V>,\nbar = [1,2],\nname: string\n) {}",
    )
    .into_iter()
    .filter(|(k, _)| *k == Parameter)
    .map(|p| p.1)
    .collect();
    assert_eq!(params, ["foo", "bar", "name"]);
}
