//! An independent benchmark binary so dependencies never enter the library.
use lipan_syntax::{Document, Language, highlight};
use std::{hint::black_box, sync::Arc, time::Instant};
use syntect::{easy::HighlightLines, highlighting::ThemeSet, parsing::SyntaxSet};
use tree_sitter_highlight::{HighlightConfiguration, HighlightEvent, Highlighter};
#[cfg(feature = "stats_alloc")]
#[global_allocator]
static GLOBAL: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;

fn measure(label: &str, mut work: impl FnMut() -> usize) {
    let count = work();
    #[cfg(feature = "stats_alloc")]
    {
        let region = stats_alloc::Region::new(GLOBAL);
        black_box(work());
        let stats = region.change();
        println!(
            "{label:25} {} allocations, {} bytes requested (Rust allocator)",
            stats.allocations, stats.bytes_allocated
        );
    }
    let mut samples = [0u128; 25];
    for ns in &mut samples {
        let now = Instant::now();
        black_box(work());
        *ns = now.elapsed().as_nanos();
    }
    samples.sort_unstable();
    println!(
        "{label:25} {:9.2} us median  {count:6} outputs",
        samples[12] as f64 / 1000.
    );
}

fn main() {
    let source: Arc<str> = std::env::args()
        .nth(1)
        .map(|p| std::fs::read_to_string(p).unwrap())
        .unwrap_or_else(|| include_str!("../../src/lexer.rs").repeat(4))
        .into();
    let alternate: Arc<str> = source.replacen("let ", "let  ", 1).into();
    let mut doc = Document::new(Language::Rust, source.clone());
    println!(
        "{} Rust bytes, {} lines, {} checkpoint bytes",
        source.len(),
        doc.line_count(),
        doc.index_bytes()
    );
    let syntaxes = SyntaxSet::load_defaults_newlines();
    let themes = ThemeSet::load_defaults();
    let rust = syntaxes.find_syntax_by_extension("rs").unwrap();
    let mut ts = Highlighter::new();
    let mut config = HighlightConfiguration::new(
        tree_sitter_rust::LANGUAGE.into(),
        "rust",
        tree_sitter_rust::HIGHLIGHTS_QUERY,
        "",
        "",
    )
    .unwrap();
    config.configure(&[
        "attribute",
        "boolean",
        "comment",
        "constant",
        "constructor",
        "escape",
        "function",
        "keyword",
        "label",
        "module",
        "number",
        "operator",
        "property",
        "punctuation",
        "string",
        "type",
        "variable",
    ]);
    measure("lipan-syntax", || {
        let mut count = 0;
        highlight(Language::Rust, &source, |t| {
            black_box(t);
            count += 1;
        });
        count
    });
    measure("syntect", || {
        let mut high = HighlightLines::new(rust, &themes.themes["base16-ocean.dark"]);
        let mut count = 0;
        for line in source.split_inclusive('\n') {
            for span in high.highlight_line(line, &syntaxes).unwrap() {
                black_box(span);
                count += 1;
            }
        }
        count
    });
    measure("tree-sitter-highlight", || {
        let mut count = 0;
        for event in ts
            .highlight(&config, source.as_bytes(), None, None, |_| None)
            .unwrap()
        {
            if let HighlightEvent::HighlightStart(_) = black_box(event.unwrap()) {
                count += 1;
            }
        }
        count
    });
    let mid = doc.line_count() / 2;
    measure("lipan viewport (50 rows)", || {
        let mut count = 0;
        doc.highlight(mid..mid + 50, |_, t| {
            black_box(t);
            count += 1;
        });
        count
    });
    if source != alternate {
        let mut flip = false;
        measure("lipan edit + restyle", || {
            flip = !flip;
            let edit = doc.update(if flip {
                alternate.clone()
            } else {
                source.clone()
            });
            let mut count = 0;
            doc.highlight(edit.new, |_, t| {
                black_box(t);
                count += 1;
            });
            count
        });
    }
}
