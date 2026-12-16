use lipan_syntax::{Kind::*, Language::*, *};
use std::borrow::Cow;

#[test]
fn rope_edits_request_only_changed_rows_until_checkpoint_convergence() {
    let mut lines = vec!["fn f() {", "/*", "hello", "*/", "}"];
    let mut index = LineIndex::new(Rust, &lines);
    for (old, replacement, expected) in [
        (2..3, vec!["one", "two"], 2..4),
        (1..2, vec![], 1..4),
        (1..1, vec!["/*"], 1..5),
        (0..1, vec!["fn g() {"], 0..1),
        (0..6, vec![], 0..0),
        (0..0, vec![""], 0..1),
    ] {
        let inserted = replacement.len();
        lines.splice(old.clone(), replacement);
        let mut seen = Vec::new();
        let change = index
            .update(old, inserted, |row| {
                seen.push(row);
                Cow::Borrowed(lines[row])
            })
            .unwrap();
        assert_eq!(change.new, expected);
        assert!(seen.into_iter().eq(expected));
        let fresh = LineIndex::new(Rust, &lines);
        assert_eq!(index.line_count(), lines.len());
        for i in 0..=lines.len() {
            assert_eq!(index.highlighter_at(i), fresh.highlighter_at(i));
        }
    }
    assert!(index.update(0..2, 0, |_| "").is_none());
    assert!(index.update(0..0, usize::MAX, |_| "").is_none());
    assert_eq!(index.line_count(), 1);
}

#[test]
fn semantic_layer_splits_tokens_spans_gaps_and_rejects_stale_positions_atomically() {
    let source = "abcdef π + x ";
    let layer = [
        Token {
            kind: Type,
            range: 1..3,
        },
        Token {
            kind: Builtin,
            range: 4..11,
        },
        Token {
            kind: Constant,
            range: 13..14,
        },
    ];
    let mut out = vec![];
    highlight_with_semantics(Rust, source, &layer, |token| {
        out.push((token.kind, &source[token.range]))
    })
    .unwrap();
    assert_eq!(
        out,
        [
            (Variable, "a"),
            (Type, "bc"),
            (Variable, "d"),
            (Builtin, "ef π +"),
            (Variable, "x"),
            (Constant, " ")
        ]
    );
    for invalid in [1..4, 7..8, 8..11, 13..13, 13..15] {
        assert_eq!(
            highlight_with_semantics(
                Rust,
                source,
                &[
                    layer[0].clone(),
                    Token {
                        kind: Function,
                        range: invalid
                    }
                ],
                |_| panic!("partial output")
            ),
            Err(InvalidToken(1))
        );
    }
}

#[test]
fn pairs_and_folds_ignore_delimiters_in_literals_and_cross_fence_mismatches() {
    let src = "~~~rs\r\nfn f() {\r\n// }\n\"[\"\n}\n[\n~~~\n~~~rs\n]\n~~~";
    let mut pairs = Vec::new();
    let mut folds = Vec::new();
    structure(
        Markdown,
        src,
        |p| pairs.push(&src[p.open..=p.close]),
        |f| folds.push((f.kind, f.rows)),
    );
    assert_eq!(pairs, ["()", "{\r\n// }\n\"[\"\n}"]);
    assert_eq!(folds, [(Punctuation, 1..5), (Code, 0..7), (Code, 7..10)]);
}

#[test]
fn custom_dialects_preserve_comments_during_streaming_and_edits() {
    static RULES: Dialect = Dialect::new(Plain)
        .words(&[("model", Keyword), ("Thing", Type)])
        .line_comments(&["%%"])
        .block_comment(Some(("(*", "*)")), true);
    static INVALID: Dialect = Dialect::new(Rust).block_comment(Some(("", "*/")), false);
    assert!(INVALID.highlighter().is_none());
    let cursor = RULES.highlighter().unwrap();
    let mut stream = Stream::from_cursor(cursor);
    let source = "(* multi\n(* nested *) *) model Thing %% end";
    let mut output = vec![];
    stream.push(&source[..14], |t| output.push((t.kind, &source[t.range])));
    stream.push(&source[14..], |t| output.push((t.kind, &source[t.range])));
    stream.finish(|t| output.push((t.kind, &source[t.range])));
    assert_eq!(
        output,
        [
            (Comment, "(* multi"),
            (Comment, "(* nested *) *)"),
            (Keyword, "model"),
            (Type, "Thing"),
            (Comment, "%% end")
        ]
    );
    let mut index = LineIndex::from_cursor(cursor, ["(* start", "model", "*)", "Thing"]);
    let change = index
        .update(0..1, 1, |i| ["", "model", "*)", "Thing"][i])
        .unwrap();
    assert_eq!(change.new, 0..3);
    index
        .highlighter_at(1)
        .unwrap()
        .line("model", |t| assert_eq!(t.kind, Keyword));
}
