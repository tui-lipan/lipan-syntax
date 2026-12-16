//! Language detection and lexical conventions.

use std::path::Path;

mod words;

pub(crate) const SINGLE: u32 = 1 << 0;
pub(crate) const BACKTICK: u32 = 1 << 1;
pub(crate) const TRIPLE: u32 = 1 << 2;
pub(crate) const NESTED: u32 = 1 << 3;
pub(crate) const MULTILINE: u32 = 1 << 4;
pub(crate) const HASH_DIRECTIVE: u32 = 1 << 5;
pub(crate) const DOLLAR: u32 = 1 << 6;
pub(crate) const REGEX: u32 = 1 << 7;
pub(crate) const MARKUP: u32 = 1 << 8;
pub(crate) const MARKDOWN: u32 = 1 << 9;
pub(crate) const DATA: u32 = 1 << 10;
pub(crate) const SQL: u32 = 1 << 11;
pub(crate) const CSS: u32 = 1 << 12;
pub(crate) const DIFF: u32 = 1 << 13;
pub(crate) const RUST: u32 = 1 << 14;
pub(crate) const PYTHON: u32 = 1 << 15;
pub(crate) const SHELL: u32 = 1 << 16;
pub(crate) const LUA: u32 = 1 << 17;
pub(crate) const CSHARP: u32 = 1 << 18;
pub(crate) const GO: u32 = 1 << 19;
pub(crate) const RUBY: u32 = 1 << 20;
pub(crate) const YAML: u32 = 1 << 21;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Profile {
    pub line: &'static [&'static str],
    pub block: Option<(&'static str, &'static str)>,
    pub flags: u32,
}

const fn profile(
    line: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    flags: u32,
) -> Profile {
    Profile { line, block, flags }
}

const fn c_style(flags: u32) -> Profile {
    profile(&["//"], Some(("/*", "*/")), flags)
}

const fn hash(flags: u32) -> Profile {
    profile(&["#"], None, flags)
}

const fn markup() -> Profile {
    profile(&[], Some(("<!--", "-->")), MARKUP | SINGLE | MULTILINE)
}

const fn shell() -> Profile {
    hash(SINGLE | BACKTICK | DOLLAR | SHELL | MULTILINE)
}

const fn js() -> Profile {
    c_style(SINGLE | BACKTICK | REGEX)
}

// Keep canonical IDs, fence aliases, file extensions and scanner settings
// together. Extensions are accepted as short names after explicit aliases.
macro_rules! languages {
    ($($(#[$attr:meta])* $variant:ident : [$id:literal $(, $alias:literal)*], [$($ext:literal),*], $profile:expr;)+) => {
        /// Supported languages and file formats.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
        #[non_exhaustive]
        pub enum Language {
            $(#[doc = concat!("Language ID `", $id, "`.")]
            $(#[$attr])*
            $variant,)+
        }

        impl Language {
            /// Every supported language, including plain text.
            pub const ALL: &'static [Language] = &[$(Self::$variant,)+];

            /// The canonical lowercase ID for this language.
            pub const fn name(self) -> &'static str {
                match self { $(Self::$variant => $id,)+ }
            }

            /// Look up a canonical ID, common alias or file extension.
            /// Names are ASCII case insensitive.
            pub fn from_name(name: &str) -> Option<Language> {
                let name = lowercase(name.trim());
                let name = name.strip_prefix("language-").unwrap_or(&name);
                if let Some(ext) = name.strip_prefix('.') {
                    return Self::extension(ext);
                }
                match name {
                    $($id $(| $alias)* => Some(Self::$variant),)+
                    _ => Self::extension(name),
                }
            }

            fn extension(ext: &str) -> Option<Language> {
                match ext {
                    $($($ext => Some(Self::$variant),)*)+
                    _ => None,
                }
            }

            pub(crate) const fn profile(self) -> Profile {
                match self { $(Self::$variant => $profile,)+ }
            }
        }
    };
}

languages! {
    #[default] Plain: ["plain", "text", "plaintext", "plain text", "text/plain", "none"], ["txt", "text"], profile(&[], None, 0);
    Rust: ["rust", "rustlang"], ["rs"], c_style(SINGLE | RUST | MULTILINE | NESTED);
    C: ["c"], ["c", "h"], c_style(SINGLE | HASH_DIRECTIVE);
    Cpp: ["cpp", "c++", "cplusplus"], ["cpp", "cc", "cxx", "c++", "hpp", "hh", "hxx", "h++", "ipp", "inl", "tpp", "ixx", "cppm"], c_style(SINGLE | HASH_DIRECTIVE);
    ObjectiveC: ["objective-c", "objc", "objectivec"], ["m"], c_style(SINGLE | HASH_DIRECTIVE);
    ObjectiveCpp: ["objective-c++", "objcpp"], ["mm"], c_style(SINGLE | HASH_DIRECTIVE);
    CSharp: ["csharp", "c#", "c-sharp"], ["cs", "csx"], c_style(SINGLE | CSHARP | HASH_DIRECTIVE | TRIPLE);
    FSharp: ["fsharp", "f#"], ["fs", "fsi", "fsx"], profile(&["//"], Some(("(*","*)")), SINGLE | NESTED | TRIPLE);
    VisualBasic: ["visual-basic", "vbnet", "vb.net"], ["vb", "vbs"], profile(&["'"], None, 0);
    Swift: ["swift"], ["swift"], c_style(TRIPLE | NESTED | HASH_DIRECTIVE);
    Go: ["go", "golang"], ["go"], c_style(SINGLE | BACKTICK | GO);
    Zig: ["zig"], ["zig", "zon"], profile(&["//"], None, SINGLE);
    D: ["d", "dlang"], ["d", "di"], c_style(SINGLE | BACKTICK);
    Nim: ["nim"], ["nim", "nims", "nimble"], profile(&["#"], Some(("#[", "]#")), SINGLE | TRIPLE | NESTED);
    Odin: ["odin"], ["odin"], c_style(SINGLE | NESTED | BACKTICK);
    V: ["v", "vlang"], ["vsh"], c_style(SINGLE | BACKTICK | NESTED);
    Java: ["java"], ["java"], c_style(SINGLE | TRIPLE);
    Kotlin: ["kotlin"], ["kt", "kts"], c_style(SINGLE | TRIPLE | NESTED);
    Scala: ["scala"], ["scala", "sc", "sbt"], c_style(SINGLE | TRIPLE | NESTED);
    Groovy: ["groovy"], ["groovy", "gradle", "gvy"], c_style(SINGLE | TRIPLE);
    Dart: ["dart"], ["dart"], c_style(SINGLE | TRIPLE | NESTED);
    JavaScript: ["javascript", "js", "node", "nodejs", "ecmascript", "text/javascript", "application/javascript"], ["js", "mjs", "cjs"], js();
    TypeScript: ["typescript", "ts", "text/typescript", "application/typescript"], ["ts", "mts", "cts"], js();
    Jsx: ["jsx", "javascriptreact"], ["jsx"], js();
    Tsx: ["tsx", "typescriptreact"], ["tsx"], js();
    CoffeeScript: ["coffeescript", "coffee-script"], ["coffee", "litcoffee"], profile(&["#"], Some(("###","###")), SINGLE | TRIPLE | BACKTICK);
    Python: ["python", "python3", "python2", "py3"], ["py", "pyi", "pyw", "pyx", "pxd"], hash(SINGLE | TRIPLE | PYTHON);
    Ruby: ["ruby"], ["rb", "rake", "ru", "gemspec", "rbs"], hash(SINGLE | BACKTICK | RUBY | MULTILINE);
    Crystal: ["crystal"], ["cr"], hash(SINGLE | BACKTICK | RUBY | MULTILINE);
    Php: ["php"], ["php", "phtml", "php3", "php4", "php5", "php7", "php8"], profile(&["//", "#"], Some(("/*","*/")), SINGLE | DOLLAR | BACKTICK | MULTILINE);
    Perl: ["perl", "perl5"], ["pl", "pm", "t", "pod"], hash(SINGLE | BACKTICK | DOLLAR | MULTILINE);
    Lua: ["lua"], ["lua"], profile(&["--"], Some(("--[[", "]]")), SINGLE | LUA);
    Luau: ["luau"], ["luau"], profile(&["--"], Some(("--[[", "]]")), SINGLE | BACKTICK | LUA);
    Tcl: ["tcl"], ["tcl", "tk"], hash(DOLLAR);
    Julia: ["julia"], ["jl"], profile(&["#"], Some(("#=","=#")), SINGLE | TRIPLE | NESTED | BACKTICK);
    R: ["r", "rscript"], ["r", "rprofile"], hash(SINGLE | BACKTICK);
    Matlab: ["matlab", "octave"], ["matlab", "octave"], profile(&["%"], Some(("%{","%}")), SINGLE);
    Fortran: ["fortran"], ["f", "for", "f77", "f90", "f95", "f03", "f08"], profile(&["!"], None, SINGLE);
    Lean: ["lean", "lean4"], ["lean"], profile(&["--"], Some(("/-", "-/")), SINGLE | NESTED);
    Gleam: ["gleam"], ["gleam"], profile(&["//"], None, MULTILINE);
    Haskell: ["haskell"], ["hs", "lhs"], profile(&["--"], Some(("{-", "-}")), SINGLE | NESTED);
    Elm: ["elm"], ["elm"], profile(&["--"], Some(("{-", "-}")), SINGLE | TRIPLE | NESTED);
    OCaml: ["ocaml"], ["ml", "mli"], profile(&[], Some(("(*","*)")), SINGLE | NESTED);
    Erlang: ["erlang"], ["erl", "hrl", "escript"], profile(&["%"], None, SINGLE);
    Elixir: ["elixir"], ["ex", "exs"], hash(SINGLE | TRIPLE);
    Clojure: ["clojure"], ["clj", "cljs", "cljc", "edn"], profile(&[";"], None, MULTILINE);
    Lisp: ["lisp", "common-lisp", "commonlisp"], ["lisp", "lsp", "cl", "el"], profile(&[";"], Some(("#|", "|#")), MULTILINE | NESTED);
    Scheme: ["scheme"], ["scm", "ss"], profile(&[";"], Some(("#|", "|#")), MULTILINE | NESTED);
    Racket: ["racket"], ["rkt", "rktl"], profile(&[";"], Some(("#|", "|#")), MULTILINE | NESTED);
    Prolog: ["prolog"], ["pro", "prolog"], profile(&["%"], Some(("/*","*/")), SINGLE);
    Ada: ["ada"], ["ada", "adb", "ads"], profile(&["--"], None, SINGLE);
    Pascal: ["pascal", "delphi"], ["pas", "pp", "dpr"], profile(&["//"], Some(("{","}")), SINGLE);
    Shell: ["shell", "sh", "shellscript", "posix", "shell-session", "console"], ["sh", "ksh", "command"], shell();
    Bash: ["bash"], ["bash", "bashrc", "bash_profile", "bash_aliases"], shell();
    Zsh: ["zsh"], ["zsh", "zshrc", "zshenv", "zprofile"], shell();
    Fish: ["fish"], ["fish"], hash(DOLLAR | SINGLE | MULTILINE);
    PowerShell: ["powershell", "pwsh"], ["ps1", "psm1", "psd1"], profile(&["#"], Some(("<#", "#>")), DOLLAR | SINGLE | MULTILINE);
    Batch: ["batch", "bat", "dos"], ["bat", "cmd"], profile(&["::", "REM ", "rem "], None, 0);
    Awk: ["awk", "gawk"], ["awk"], hash(DOLLAR);
    Makefile: ["makefile", "make", "gmake"], ["mk", "mak"], hash(DOLLAR | SINGLE);
    CMake: ["cmake"], ["cmake"], profile(&["#"], Some(("#[[", "]]")), DOLLAR);
    Dockerfile: ["dockerfile", "docker", "containerfile"], ["dockerfile", "containerfile"], hash(DOLLAR | SINGLE);
    Nix: ["nix"], ["nix"], profile(&["#"], Some(("/*","*/")), SINGLE | DOLLAR);
    Terraform: ["terraform", "hcl"], ["tf", "tfvars", "hcl"], profile(&["#", "//"], Some(("/*","*/")), DOLLAR | DATA);
    Starlark: ["starlark", "bazel"], ["bzl", "bazel", "star"], hash(SINGLE | TRIPLE | PYTHON);
    Json: ["json", "application/json"], ["json", "jsonl", "ndjson", "geojson", "ipynb", "webmanifest"], profile(&[], None, DATA);
    Jsonc: ["jsonc", "json5"], ["jsonc", "json5"], c_style(DATA | SINGLE);
    Yaml: ["yaml", "application/yaml"], ["yaml", "yml"], hash(DATA | SINGLE | YAML);
    Ron: ["ron", "rusty-object-notation"], ["ron"], c_style(DATA | SINGLE | RUST | MULTILINE | NESTED);
    Toml: ["toml"], ["toml"], hash(DATA | SINGLE | TRIPLE);
    Ini: ["ini", "properties"], ["ini", "cfg", "conf", "properties", "editorconfig", "desktop"], profile(&[";", "#"], None, DATA | SINGLE);
    Dotenv: ["dotenv", "env"], ["env"], hash(DATA | SINGLE | DOLLAR);
    Html: ["html", "html5", "text/html"], ["html", "htm", "xhtml"], markup();
    Xml: ["xml", "text/xml", "application/xml"], ["xml", "xsl", "xslt", "xsd", "svg", "rss", "atom", "plist", "csproj", "xaml"], markup();
    Vue: ["vue"], ["vue"], markup();
    Svelte: ["svelte"], ["svelte"], markup();
    Css: ["css", "text/css"], ["css"], profile(&[], Some(("/*", "*/")), SINGLE | CSS);
    Scss: ["scss"], ["scss"], c_style(SINGLE | CSS | DOLLAR);
    Sass: ["sass"], ["sass"], c_style(SINGLE | CSS | DOLLAR);
    Less: ["less"], ["less"], c_style(SINGLE | CSS);
    Markdown: ["markdown", "commonmark", "gfm", "text/markdown"], ["md", "mdx", "markdown", "mdown", "mkd"], profile(&[], Some(("<!--","-->")), MARKDOWN | BACKTICK);
    Latex: ["latex", "tex"], ["tex", "sty", "cls", "ltx"], profile(&["%"], None, 0);
    Diff: ["diff", "patch", "udiff"], ["diff", "patch"], profile(&[], None, DIFF);
    Sql: ["sql", "sqlite", "mysql", "postgres", "postgresql", "pgsql", "tsql", "plsql"], ["sql", "ddl", "dml", "psql"], profile(&["--"], Some(("/*","*/")), SINGLE | BACKTICK | MULTILINE | SQL);
    Graphql: ["graphql", "gql"], ["graphql", "gql", "graphqls"], hash(TRIPLE);
    Protobuf: ["protobuf", "proto3"], ["proto"], c_style(SINGLE);
    Thrift: ["thrift"], ["thrift"], profile(&["#", "//"], Some(("/*","*/")), SINGLE);
    Solidity: ["solidity"], ["sol"], c_style(SINGLE);
    Glsl: ["glsl", "shader"], ["glsl", "vert", "frag", "geom", "tesc", "tese", "comp"], c_style(HASH_DIRECTIVE);
    Hlsl: ["hlsl"], ["hlsl", "hlsli", "fx"], c_style(HASH_DIRECTIVE);
    Wgsl: ["wgsl"], ["wgsl"], c_style(NESTED);
    Verilog: ["verilog"], ["v", "vh"], c_style(0);
    SystemVerilog: ["systemverilog"], ["sv", "svh"], c_style(0);
    Vhdl: ["vhdl"], ["vhd", "vhdl"], profile(&["--"], None, SINGLE);
    Assembly: ["assembly", "asm", "nasm", "x86"], ["s", "asm", "inc"], profile(&[";", "//"], None, SINGLE);
    Wat: ["wat", "webassembly", "wast"], ["wat", "wast"], profile(&[";;"], Some(("(;", ";)")), NESTED);
    Gdscript: ["gdscript"], ["gd"], hash(SINGLE | TRIPLE);
    Haxe: ["haxe"], ["hx"], c_style(SINGLE | HASH_DIRECTIVE);
    Qml: ["qml"], ["qml", "qmltypes"], js();
    XQuery: ["xquery"], ["xq", "xql", "xquery"], profile(&[], Some(("(:", ":)")), SINGLE | NESTED);
    Cobol: ["cobol"], ["cob", "cbl", "cpy"], profile(&["*>"], None, SINGLE);
}

fn lowercase(s: &str) -> std::borrow::Cow<'_, str> {
    if s.bytes().any(|b| b.is_ascii_uppercase()) {
        s.to_ascii_lowercase().into()
    } else {
        s.into()
    }
}

impl Language {
    /// Detect a language from a filename or path without touching the filesystem.
    /// Special names take precedence over extensions.
    pub fn from_path(path: impl AsRef<Path>) -> Option<Self> {
        let path = path.as_ref();
        let Some(file) = path.file_name()?.to_str() else {
            return Self::extension(&lowercase(path.extension()?.to_str()?));
        };
        // Editors can display paths originating on a different platform.
        let file = file.rsplit('\\').next()?;
        if file.ends_with(".C") || file.ends_with(".H") {
            return Some(Self::Cpp);
        }
        let name = lowercase(file);
        Some(match name.as_ref() {
            "dockerfile" | "containerfile" => Self::Dockerfile,
            "makefile" | "gnumakefile" | "bsdmakefile" | "makefile.am" | "makefile.in" => {
                Self::Makefile
            }
            "cmakelists.txt" => Self::CMake,
            "gemfile" | "rakefile" | "guardfile" | "podfile" | "vagrantfile" | "fastfile"
            | "brewfile" | "capfile" | "berksfile" | "appfile" | ".irbrc" => Self::Ruby,
            ".profile" | ".kshrc" | ".xinitrc" | ".xsession" | ".envrc" | "configure"
            | "pkgbuild" | "apkbuild" => Self::Shell,
            ".bash_logout" | "bash.bashrc" => Self::Bash,
            ".zlogin" | ".zlogout" => Self::Zsh,
            ".gitconfig" | ".gitmodules" | ".gitattributes" | ".npmrc" | ".pypirc" | "pip.conf" => {
                Self::Ini
            }
            "cargo.lock" | "poetry.lock" | "uv.lock" | "pipfile" | "gopkg.lock" => Self::Toml,
            "composer.lock" | "pipfile.lock" | "flake.lock" | ".prettierrc" | ".babelrc" => {
                Self::Json
            }
            "tsconfig.json" | "jsconfig.json" | "deno.jsonc" | ".eslintrc" => Self::Jsonc,
            ".clang-format" | ".clang-tidy" | ".yamllint" | ".rubocop.yml" => Self::Yaml,
            "build" | "workspace" | "buck" => Self::Starlark,
            "jenkinsfile" => Self::Groovy,
            "sconstruct" | "sconscript" | "wscript" | ".pythonrc" => Self::Python,
            "license" | "licence" | "authors" | "copying" | "readme" | "changelog" => Self::Plain,
            _ if name.starts_with("dockerfile.") || name.starts_with("containerfile.") => {
                Self::Dockerfile
            }
            _ if name.starts_with(".env.") => Self::Dotenv,
            _ if name.starts_with("tsconfig.") && name.ends_with(".json") => Self::Jsonc,
            _ => return Self::extension(name.rsplit_once('.')?.1),
        })
    }

    /// Detect a script interpreter from its first line, including `env -S`.
    pub fn from_shebang(source: &str) -> Option<Self> {
        let line = source
            .strip_prefix('\u{feff}')
            .unwrap_or(source)
            .strip_prefix("#!")?;
        let mut words = line.lines().next()?.split_ascii_whitespace();
        fn basename(s: &str) -> &str {
            s.rsplit(['/', '\\']).next().unwrap_or_default()
        }
        let mut binary = basename(words.next()?);
        if binary == "env" {
            loop {
                let arg = words.next()?;
                if matches!(arg, "-u" | "--unset" | "-C" | "--chdir") {
                    words.next()?;
                    continue;
                }
                if arg.starts_with('-') || arg.contains('=') {
                    continue;
                }
                binary = basename(arg.trim_matches(['\'', '"']));
                break;
            }
        }
        let binary = binary.strip_suffix(".exe").unwrap_or(binary);
        let command = binary.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
        Some(match command {
            "python" | "pypy" | "jython" | "ipython" => Self::Python,
            "bash" => Self::Bash,
            "dash" | "ash" | "sh" | "ksh" | "mksh" => Self::Shell,
            "zsh" => Self::Zsh,
            "fish" => Self::Fish,
            "pwsh" | "powershell" => Self::PowerShell,
            "node" | "nodejs" | "bun" | "qjs" => Self::JavaScript,
            "ts-node" | "tsx" | "deno" => Self::TypeScript,
            "ruby" | "jruby" => Self::Ruby,
            "perl" => Self::Perl,
            "php" => Self::Php,
            "lua" | "luajit" => Self::Lua,
            "awk" | "gawk" | "mawk" | "nawk" => Self::Awk,
            "tclsh" | "wish" => Self::Tcl,
            "Rscript" | "R" => Self::R,
            "julia" => Self::Julia,
            "groovy" => Self::Groovy,
            "elixir" => Self::Elixir,
            "escript" => Self::Erlang,
            "runghc" | "runhaskell" => Self::Haskell,
            "clojure" | "bb" => Self::Clojure,
            "guile" | "scheme" => Self::Scheme,
            "racket" => Self::Racket,
            "swift" => Self::Swift,
            "rust-script" | "cargo" => Self::Rust,
            "scala" | "scala-cli" => Self::Scala,
            "crystal" => Self::Crystal,
            "make" | "gmake" => Self::Makefile,
            "nix-shell" => Self::Shell,
            "swipl" => Self::Prolog,
            "octave" => Self::Matlab,
            _ => return None,
        })
    }

    /// Prefer an explicit interpreter, then the path, then distinctive document headers.
    /// Unknown input falls back to [`Language::Plain`].
    pub fn detect(path: &str, source: &str) -> Self {
        if let Some(language) = Self::from_shebang(source) {
            return language;
        }
        let start = source.trim_start_matches('\u{feff}').trim_start();
        if let Some(language) = Self::from_path(path) {
            return match language {
                Self::ObjectiveC
                    if start.starts_with('%')
                        || start.starts_with("function ")
                        || start.starts_with("classdef ") =>
                {
                    Self::Matlab
                }
                Self::Perl if start.starts_with(":-") => Self::Prolog,
                Self::Verilog
                    if start.starts_with("module main\n")
                        || start.starts_with("module main\r\n") =>
                {
                    Self::V
                }
                _ => language,
            };
        }
        if start.starts_with("<?xml") {
            Self::Xml
        } else if start.starts_with("<?php") {
            Self::Php
        } else if start
            .get(..15)
            .is_some_and(|s| s.eq_ignore_ascii_case("<!doctype html>"))
            || start.starts_with("<html>")
        {
            Self::Html
        } else if start.starts_with("diff --git ")
            || (start.starts_with("--- ")
                && start
                    .lines()
                    .nth(1)
                    .is_some_and(|line| line.starts_with("+++ ")))
        {
            Self::Diff
        } else {
            Self::Plain
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Language::{self, *};
    use crate::{Kind, highlight};

    #[test]
    fn canonical_ids_round_trip_and_aliases_accept_fence_spelling() {
        for &lang in Language::ALL {
            assert_eq!(Language::from_name(lang.name()), Some(lang));
        }
        for (alias, expected) in [
            ("language-C++", Cpp),
            (" C# ", CSharp),
            ("JS", JavaScript),
            (".TSX", Tsx),
            ("sh", Shell),
            ("rs", Rust),
            ("postgresql", Sql),
        ] {
            assert_eq!(Language::from_name(alias), Some(expected), "{alias}");
        }
        assert_eq!(Language::from_name(""), None);
        assert_eq!(Language::from_name("not-a-language"), None);
    }

    #[test]
    fn filenames_and_headers_resolve_ambiguous_extensions() {
        for (path, expected) in [
            ("lib/CMakeLists.txt", CMake),
            ("lib/notes.txt", Plain),
            (r"C:\code\Dockerfile.dev", Dockerfile),
            ("web/.env.production", Dotenv),
            ("src/lib.d.ts", TypeScript),
            ("src/main.C", Cpp),
            ("main.c", C),
            ("src/猫.RS", Rust),
            ("tsconfig.base.json", Jsonc),
            ("Cargo.lock", Toml),
            ("Gemfile", Ruby),
        ] {
            assert_eq!(Language::from_path(path), Some(expected), "{path}");
        }
        assert_eq!(Language::from_path("src.rs/unknown"), None);
        assert_eq!(
            Language::detect("main.m", "#import <Foundation.h>"),
            ObjectiveC
        );
        assert_eq!(Language::detect("main.m", "function y = f(x)"), Matlab);
        assert_eq!(Language::detect("main.pl", ":- module(x, [])."), Prolog);
        assert_eq!(Language::detect("", "--- a/main.rs\n+++ b/main.rs"), Diff);
        assert_eq!(Language::detect("", "---\nname: test"), Plain);
    }

    #[test]
    fn detect_handles_interpreter_settings_and_limits_search_to_the_first_line() {
        for (source, expected) in [
            ("#!/usr/bin/env -S python3.12 -u\r\nprint(0)", Python),
            ("#! /bin/bash -e", Bash),
            (
                "\u{feff}#!/usr/bin/env -u NAME NODE_ENV=dev node",
                JavaScript,
            ),
            ("#!/bin/sh\n#! /bin/bash", Shell),
            ("#!/usr/bin/env -S\npython3", Plain),
            ("#!/usr/bin/pythonista", Plain),
            ("#![deny(warnings)]", Plain),
        ] {
            assert_eq!(Language::detect("script", source), expected, "{source:?}");
        }
        assert_eq!(Language::detect("script.sh", "#!/bin/zsh"), Zsh);
    }

    #[test]
    fn word_roles_respect_language_and_case() {
        for (lang, word, expected) in [
            (Rust, "struct", Kind::Keyword),
            (Rust, "usize", Kind::Type),
            (TypeScript, "readonly", Kind::Keyword),
            (JavaScript, "readonly", Kind::Variable),
            (Sql, "sELeCt", Kind::Keyword),
            (Sql, "COUNT", Kind::Builtin),
            (Python, "print", Kind::Builtin),
            (Python, "true", Kind::Variable),
            (Python, "True", Kind::Boolean),
            (Json, "true", Kind::Boolean),
            (Dockerfile, "From", Kind::Keyword),
            (Zig, "u19", Kind::Type),
            (Zig, "user", Kind::Variable),
        ] {
            let mut found = Vec::new();
            highlight(lang, word, |token| found.push(token.kind));
            assert_eq!(found, [expected], "{lang:?} {word}");
        }
    }
}
