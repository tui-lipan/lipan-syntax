//! Reproducible, byte-weighted comparison against tree-sitter highlight
//! queries. Code is read as data at a fixed commit. Nothing is executed.
use lipan_syntax::{Kind, Language, highlight};
use std::{hint::black_box, process::Command, time::Instant};
use syntect::parsing::{ParseState, ScopeStack, SyntaxSet};
use tree_sitter_highlight::{HighlightConfiguration, HighlightEvent, Highlighter};

const REV: &str = "03420e7364d32fb5e1cc2bb0816181c69c8c3f40";
const FILES: &[&str] = &[
    "src/dnd/stream.rs",
    "src/dnd/wire.rs",
    "src/widgets/document_view/mod.rs",
    "scripts/bump_version.py",
    "scripts/release_notes.py",
    "examples/control/client.py",
    "examples/web/shared/sgr_mouse.js",
];

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    #[default]
    Other,
    Comment,
    String,
    Number,
    Keyword,
    Function,
    Type,
}

fn lipan(language: Language, text: &str) -> Vec<Role> {
    let mut surface = vec![Role::Other; text.len()];
    highlight(language, text, |token| {
        surface[token.range].fill(match token.kind {
            Kind::Comment => Role::Comment,
            Kind::Regex | Kind::Escape | Kind::String => Role::String,
            Kind::Number => Role::Number,
            Kind::Keyword => Role::Keyword,
            Kind::Function | Kind::Macro => Role::Function,
            Kind::Type => Role::Type,
            _ => Role::Other,
        });
    });
    surface
}

fn reference(language: Language, text: &str) -> Vec<Role> {
    use Language::*;
    let (grammar, query) = match language {
        Rust => (
            tree_sitter_rust::LANGUAGE,
            tree_sitter_rust::HIGHLIGHTS_QUERY,
        ),
        Python => (
            tree_sitter_python::LANGUAGE,
            tree_sitter_python::HIGHLIGHTS_QUERY,
        ),
        JavaScript => (
            tree_sitter_javascript::LANGUAGE,
            tree_sitter_javascript::HIGHLIGHT_QUERY,
        ),
        _ => unreachable!(),
    };
    let mut cfg =
        HighlightConfiguration::new(grammar.into(), language.name(), query, "", "").unwrap();
    let roles = [
        ("comment", Role::Comment),
        ("string", Role::String),
        ("escape", Role::String),
        ("number", Role::Number),
        ("keyword", Role::Keyword),
        ("function", Role::Function),
        ("type", Role::Type),
    ];
    cfg.configure(&roles.map(|p| p.0));
    let mut stack = vec![];
    let mut surface = vec![Role::Other; text.len()];
    let mut parser = Highlighter::new();
    for event in parser
        .highlight(&cfg, text.as_bytes(), None, None, |_| None)
        .unwrap()
    {
        match event.unwrap() {
            HighlightEvent::HighlightStart(id) => stack.push(roles[id.0].1),
            HighlightEvent::HighlightEnd => {
                stack.pop();
            }
            HighlightEvent::Source { start, end } => {
                if let Some(role) = stack.last() {
                    surface[start..end].fill(*role);
                }
            }
        }
    }
    surface
}

fn syntect_role(stack: &ScopeStack) -> Role {
    for scope in stack.as_slice().iter().rev() {
        let name = scope.build_string();
        if name.starts_with("comment.") {
            return Role::Comment;
        }
        if name.starts_with("string.") || name.starts_with("constant.character.escape") {
            return Role::String;
        }
        if name.starts_with("constant.numeric") {
            return Role::Number;
        }
        if name.starts_with("keyword.control")
            || name.starts_with("storage.type")
            || name.starts_with("storage.modifier")
        {
            return Role::Keyword;
        }
        if name.starts_with("entity.name.function")
            || name.starts_with("variable.function")
            || name.starts_with("support.function")
        {
            return Role::Function;
        }
        if name.starts_with("entity.name.type") || name.starts_with("support.type") {
            return Role::Type;
        }
    }
    Role::Other
}

fn syntect(set: &SyntaxSet, ext: &str, text: &str) -> Vec<Role> {
    let mut parser = ParseState::new(set.find_syntax_by_extension(ext).unwrap());
    let mut stack = ScopeStack::new();
    let mut surface = vec![Role::Other; text.len()];
    let mut base = 0;
    for line in text.split_inclusive('\n') {
        let mut start = 0;
        for (end, op) in parser.parse_line(line, set).unwrap() {
            if start < end {
                surface[base + start..base + end].fill(syntect_role(&stack));
            }
            stack.apply(&op).unwrap();
            start = end;
        }
        surface[base + start..base + line.len()].fill(syntect_role(&stack));
        base += line.len();
    }
    surface
}

#[derive(Default)]
struct Score {
    actual: usize,
    expected: usize,
    matches: usize,
}
impl Score {
    fn add(&mut self, text: &str, reference: &[Role], candidate: &[Role]) {
        for ((byte, &expected), &actual) in text.bytes().zip(reference).zip(candidate) {
            if byte.is_ascii_whitespace() {
                continue;
            }
            self.expected += usize::from(expected != Role::Other);
            self.actual += usize::from(actual != Role::Other);
            self.matches += usize::from(expected != Role::Other && expected == actual);
        }
    }
    fn f1(&self) -> f64 {
        200. * self.matches as f64 / (self.actual + self.expected).max(1) as f64
    }
}

fn micros(mut work: impl FnMut()) -> f64 {
    work();
    let mut samples = [0u128; 25];
    for ns in &mut samples {
        let now = Instant::now();
        work();
        *ns = now.elapsed().as_nanos();
    }
    samples.sort_unstable();
    samples[12] as f64 / 1000.
}

pub fn run(root: &str) {
    println!("Role agreement with tree-sitter highlight queries at {REV}");
    println!(
        "File                                                       Bytes    Lipan F1    Syntect F1     0.1.0 µs    Current µs"
    );
    let mut scores = [Score::default(), Score::default()];
    let syntax = SyntaxSet::load_defaults_newlines();
    let mut bytes = 0;
    for path in FILES {
        let output = Command::new("git")
            .args(["-C", root, "show", &format!("{REV}:{path}")])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let source = String::from_utf8(output.stdout).unwrap();
        let lang = Language::from_path(path).unwrap();
        let expected = reference(lang, &source);
        let mut row = [Score::default(), Score::default()];
        for (i, surface) in [
            lipan(lang, &source),
            syntect(&syntax, path.rsplit('.').next().unwrap(), &source),
        ]
        .into_iter()
        .enumerate()
        {
            scores[i].add(&source, &expected, &surface);
            row[i].add(&source, &expected, &surface);
        }
        let old_lang = lipan_syntax_v1::Language::from_path(path).unwrap();
        let old = micros(|| {
            lipan_syntax_v1::highlight(old_lang, &source, |token| {
                black_box(token);
            })
        });
        let new = micros(|| {
            highlight(lang, &source, |token| {
                black_box(token);
            })
        });
        bytes += source.len();
        println!(
            "{path:56} {:7} {:10.2}% {:12.2}% {old:12.2} {new:12.2}",
            source.len(),
            row[0].f1(),
            row[1].f1()
        );
    }
    println!(
        "{:56} {bytes:7} {:10.2}% {:12.2}%",
        "Combined",
        scores[0].f1(),
        scores[1].f1()
    );
}
