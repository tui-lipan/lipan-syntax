//! Word lists expand to static string matches. No runtime dictionaries,
//! initialization or heap allocation on the identifier path.

use super::Language;
use crate::Kind;

macro_rules! words {
    ($word:expr; $($kind:ident: $($token:ident)+;)+) => {
        match $word {
            $($(stringify!($token))|+ => Some(Kind::$kind),)+
            _ => None,
        }
    };
}

impl Language {
    pub(crate) fn classify(self, word: &str) -> Option<Kind> {
        use Language::*;

        // No reserved word below exceeds this bound. Keep case-insensitive
        // languages off the allocator even for mixed-case SQL keywords.
        let mut folded = [0; 48];
        let word = if matches!(
            self,
            Sql | VisualBasic
                | Fortran
                | Lisp
                | Ada
                | Pascal
                | PowerShell
                | Batch
                | CMake
                | Dockerfile
                | Vhdl
                | Assembly
                | Cobol
                | Php
                | Yaml
                | Ini
                | Css
                | Scss
                | Sass
                | Less
        ) && word.bytes().any(|b| b.is_ascii_uppercase())
        {
            let bytes = folded.get_mut(..word.len())?;
            bytes.copy_from_slice(word.as_bytes());
            bytes.make_ascii_lowercase();
            std::str::from_utf8(bytes).ok()?
        } else {
            word
        };

        match self {
            Rust => words!(word;
                Keyword: as async await break const continue crate dyn else enum extern fn for if
                    impl in let loop match mod move mut pub ref return self static struct super
                    trait type unsafe use where while yield abstract become box do final macro
                    override priv typeof unsized virtual try gen union macro_rules;
                Boolean: true false;
                Type: bool char str f16 f32 f64 f128 i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128
                    usize Self Option Result Vec String Box Arc Rc Cow RefCell Cell HashMap HashSet
                    BTreeMap BTreeSet Path PathBuf Duration Pin Poll Iterator IntoIterator Future
                    Send Sync Unpin Clone Copy Debug Default Display Drop Eq Ord PartialEq PartialOrd
                    Sized ToString From Into TryFrom TryInto AsRef AsMut Fn FnMut FnOnce;
                Builtin: Some Ok Err drop size_of size_of_val align_of align_of_val;
                Constant: None;
                Namespace: std core alloc;
            ),
            C => c(word),
            Cpp => cpp(word),
            ObjectiveC | ObjectiveCpp => words!(word;
                Keyword: interface implementation protocol class category property synthesize
                    dynamic optional required autoreleasepool synchronized selector end throw
                    self super try catch finally import public private protected package
                    nonatomic atomic retain weak strong assign copy readonly readwrite;
                Boolean: YES NO;
                Type: id BOOL Class SEL instancetype NSObject NSArray NSDictionary NSString
                    NSInteger NSUInteger CGFloat NSError NSURL NSData;
                Constant: nil Nil;
                Builtin: NSLog NSAssert;
            )
            .or_else(|| {
                if self == ObjectiveCpp {
                    cpp(word)
                } else {
                    c(word)
                }
            }),
            CSharp => words!(word;
                Keyword: abstract as base break case catch checked class const continue default
                    delegate do else enum event explicit extern finally fixed for foreach goto if
                    implicit in interface internal is lock namespace new operator out override params
                    private protected public readonly ref return sealed sizeof stackalloc static
                    struct switch this throw try typeof unchecked unsafe using virtual volatile
                    while add alias and async await by descending dynamic equals file from get
                    global group init into join let nameof not on or orderby partial record remove
                    required select set value var when where with yield;
                Type: bool byte char decimal double float int long nint nuint object sbyte short
                    string uint ulong ushort void Task ValueTask List Dictionary IEnumerable
                    IDisposable Guid DateTime Func Action Exception;
                Boolean: true false;
                Constant: null;
                Namespace: System;
                Builtin: Console Math Array Convert;
            ),
            FSharp => words!(word;
                Keyword: abstract and as assert base begin class default delegate do done
                    downcast downto elif else end exception extern finally fixed for fun function
                    global if in inherit inline interface internal lazy let match member module
                    mutable namespace new of open or override private public rec return static
                    struct then to try type upcast use val void when while with yield;
                Type: int int64 byte float decimal char bool string list seq array option unit Async;
                Builtin: Some Ok Error ignore printf printfn failwith sprintf fst snd;
                Boolean: true false;
                Constant: None null;
            ),
            VisualBasic => words!(word;
                Keyword: addhandler addressof alias as byref byval call case catch class const
                    continue declare default delegate dim do each else elseif end enum event exit
                    finally for friend function get goto if implements imports in inherits interface
                    is let loop me module namespace new next of on optional out overrides private
                    property protected public return select set shared static step structure sub
                    then throw to try until using while with;
                Operator: and or not xor mod andalso orelse;
                Type: boolean byte char date decimal double integer long object short single string;
                Boolean: true false;
                Constant: nothing;
                Builtin: cint cstr len msgbox ubound lbound;
            ),
            Swift => words!(word;
                Keyword: actor any as associatedtype async await break case catch class continue
                    convenience default defer deinit do dynamic else enum extension fallthrough
                    fileprivate final for func get guard if import in indirect init inout internal
                    is lazy let mutating nonisolated open operator override private protocol public
                    rethrows return self set some static struct subscript super switch throw throws
                    try typealias var weak where while;
                Type: Any Array Bool Character Dictionary Double Float Int Int8 Int16 Int32 Int64
                    UInt UInt8 UInt16 UInt32 UInt64 Optional Result Self Set String Void Never;
                Builtin: print debugPrint dump assert fatalError precondition stride zip min max;
                Boolean: true false;
                Constant: nil;
            ),
            Go => words!(word;
                Keyword: break case chan const continue default defer else fallthrough for func go
                    goto if import interface map package range return select struct switch type var;
                Type: any comparable bool byte complex64 complex128 error float32 float64 int int8
                    int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr;
                Builtin: append cap clear close complex copy delete imag len make max min new panic
                    print println real recover;
                Boolean: true false;
                Constant: iota nil;
            ),
            Zig => words!(word;
                Keyword: addrspace align allowzero and anyframe anytype asm async await break
                    callconv catch comptime const continue defer else enum errdefer error export
                    extern fn for if inline linksection noalias noinline nosuspend opaque or orelse
                    packed pub resume return struct suspend switch test threadlocal try union
                    unreachable usingnamespace var volatile while;
                Type: void type bool noreturn comptime_int comptime_float anyerror anyopaque
                    usize isize f16 f32 f64 f80 f128;
                Builtin: import as intCast ptrCast bitCast TypeOf typeInfo sizeOf alignOf memcpy
                    memset panic compileError embedFile field This;
                Boolean: true false;
                Constant: null undefined;
            )
            .or_else(|| {
                let digits = word.strip_prefix(['i', 'u'])?;
                (digits.len() <= 5 && digits.parse::<u16>().is_ok()).then_some(Kind::Type)
            }),
            D => words!(word;
                Keyword: abstract alias align asm assert auto body break case cast catch class
                    const continue debug default delegate delete deprecated do else enum export
                    extern final finally for foreach foreach_reverse function goto if immutable
                    import in inout interface invariant is lazy mixin module new nothrow out
                    override package pragma private protected public pure ref return scope shared
                    static struct super switch synchronized template this throw try typedef
                    typeid typeof union unittest version while with;
                Type: bool byte ubyte short ushort int uint long ulong char wchar dchar float
                    double real void string size_t;
                Constant: null;
                Boolean: true false;
                Builtin: write writeln readln format;
            ),
            Nim => words!(word;
                Keyword: addr and as asm bind block break case cast concept const continue
                    converter defer discard distinct div do elif else end enum except export finally
                    for from func if import in include interface is isnot iterator let macro method
                    mixin mod not notin object of or out proc ptr raise ref return shl shr static
                    template try tuple type using var when while xor yield;
                Type: int uint float float32 float64 bool string char seq array set range auto;
                Boolean: true false;
                Constant: nil;
                Builtin: echo len high low new inc dec add assert repr;
            ),
            Odin => words!(word;
                Keyword: package import foreign when for if else switch case defer return break
                    continue fallthrough using in not_in or_else or_return do proc struct union enum
                    bit_set bit_field distinct typeid where context cast transmute auto_cast;
                Type: bool int uint uintptr rune string cstring rawptr any u8 u16 u32 u64 i8 i16
                    i32 i64 f32 f64 map matrix dynamic;
                Boolean: true false;
                Constant: nil;
                Builtin: len cap make delete append new free size_of align_of type_of;
            ),
            V => words!(word;
                Keyword: as asm assert break chan const continue defer else enum fn for go goto
                    if import in interface is lock match module mut or pub return rlock select
                    shared sizeof spawn static struct type typeof union unsafe;
                Type: int i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 bool byte char rune string voidptr map;
                Boolean: true false;
                Constant: none;
                Builtin: println print eprintln panic exit dump;
            ),
            Java => java(word),
            Kotlin => words!(word;
                Keyword: as break class continue do else for fun if in interface is object package
                    return super this throw try typealias typeof val var when while by catch
                    constructor delegate dynamic field file finally get import init param set
                    where actual abstract annotation companion const crossinline data enum
                    expect external final infix inline inner internal lateinit noinline open
                    operator out override private protected public reified sealed suspend vararg;
                Type: Any Array Boolean Byte Char Double Float Int List Long Map MutableList
                    MutableMap Nothing Number Pair Result Sequence Set Short String Unit;
                Builtin: print println readLine listOf mapOf mutableListOf setOf arrayOf require
                    check lazy run with also apply;
                Boolean: true false;
                Constant: null;
            ),
            Scala => words!(word;
                Keyword: abstract case catch class def do else enum export extends final finally
                    for forSome given if implicit import inline lazy match new object opaque open
                    override package private protected return sealed super then this throw trait
                    try type using val var while with yield end extension;
                Type: Any AnyRef AnyVal Unit Int Long Short Float Double Char Byte Boolean
                    String List Option Seq Set Map Vector Future Either Nothing;
                Boolean: true false;
                Constant: null None;
                Builtin: Some Left Right println print require assert;
            ),
            Groovy => words!(word;
                Keyword: as def in trait closure it;
                Builtin: println print printf sleep evaluate;
            )
            .or_else(|| java(word)),
            Dart => words!(word;
                Keyword: abstract as assert async await base break case catch class const continue
                    covariant default deferred do else enum export extends extension external
                    factory final finally for get hide if implements import in interface is late
                    library mixin new of on operator part required rethrow return sealed set show
                    static super switch sync this throw try typedef var when while with yield;
                Type: bool int double num dynamic void String Future List Iterable Stream Set Map
                    Object Never Function Record;
                Boolean: true false;
                Constant: null;
                Builtin: print identical;
            ),
            JavaScript | Jsx => js(word),
            TypeScript | Tsx => words!(word;
                Keyword: abstract accessor as asserts declare enum implements infer interface is
                    keyof module namespace override private protected public readonly satisfies
                    type unique using;
                Type: any bigint boolean never number object string symbol unknown void ArrayLike
                    Readonly Partial Required Pick Omit Exclude Extract Record ReturnType
                    Parameters NonNullable Awaited;
            )
            .or_else(|| js(word)),
            CoffeeScript => words!(word;
                Keyword: and or not is isnt if else then unless for in of by when while until
                    loop break continue return throw try catch finally switch class extends super
                    this new do import export from as yield await;
                Boolean: true false yes no on off;
                Constant: null undefined;
            ),
            Python => python(word),
            Starlark => words!(word;
                Keyword: def if elif else for in return break continue pass load lambda;
                Operator: and or not;
                Boolean: True False;
                Constant: None;
                Builtin: rule provider struct depset attr native select glob fail print len dict
                    list tuple sorted type str range zip enumerate repr;
            ),
            Ruby | Crystal => words!(word;
                Keyword: alias and begin break case class def defined do else elsif end ensure
                    for if in module next not or redo rescue retry return self super then undef
                    unless until when while yield BEGIN END;
                Type: Array Class Hash Integer Object String Symbol Float Range Time Proc;
                Boolean: true false;
                Constant: nil __FILE__ __LINE__ __ENCODING__;
                Builtin: puts print p warn raise require require_relative load include extend
                    attr_accessor attr_reader attr_writer private protected public lambda proc
                    loop exit rand gets sleep;
            )
            .or_else(|| match self {
                Crystal => words!(word;
                    Keyword: abstract annotation enum fun lib macro of out pointerof sizeof
                        struct type typeof union uninitialized;
                    Type: Int32 Int64 UInt64 Bool Float32 Float64 Pointer Slice;
                ),
                _ => None,
            }),
            Php => words!(word;
                Keyword: abstract and array as break callable case catch class clone const continue
                    declare default die do echo else elseif empty enddeclare endfor endforeach
                    endif endswitch endwhile enum eval exit extends final finally fn for foreach
                    function global goto if implements include include_once instanceof insteadof
                    interface isset list match namespace new or print private protected public
                    readonly require require_once return static switch throw trait try unset use
                    var while xor yield from;
                Type: bool int float string object iterable mixed void never self parent;
                Boolean: true false;
                Constant: null __file__ __line__ __dir__;
                Builtin: count strlen printf sprintf var_dump array_map array_filter explode implode
                    json_encode json_decode in_array trim str_replace is_array is_string;
            ),
            Perl => words!(word;
                Keyword: my our local state sub package use no require return if else elsif unless
                    while until for foreach last next redo goto given when continue do eval
                    bless undef and or xor not eq ne gt lt ge le BEGIN END;
                Builtin: print say printf die warn open close chomp push pop shift unshift split
                    join scalar reverse map sort grep keys values length substr exists delete;
            ),
            Lua | Luau => words!(word;
                Keyword: and break do else elseif end for function goto if in local not or repeat
                    return then until while;
                Boolean: true false;
                Constant: nil _VERSION;
                Builtin: assert collectgarbage dofile error getmetatable ipairs load loadfile
                    next pairs pcall print rawequal rawget rawlen rawset require select
                    setmetatable tonumber tostring type warn xpcall;
                Namespace: coroutine debug io math os package string table utf8;
            )
            .or_else(|| match self {
                Luau => words!(word;
                    Keyword: continue export;
                    Type: number boolean any unknown never thread;
                    Builtin: typeof task game workspace;
                ),
                _ => None,
            }),
            Tcl => words!(word;
                Keyword: proc return break continue for foreach while if elseif else switch
                    catch try finally error eval namespace variable global upvar uplevel;
                Builtin: set unset puts gets append expr incr list lappend lindex llength
                    string array dict regexp regsub file open close source package;
            ),
            Julia => words!(word;
                Keyword: abstract baremodule begin break catch const continue do else elseif end
                    export finally for function global if import in isa let local macro module
                    mutable primitive quote return struct try type using where while;
                Type: Any Array Bool Char Dict Float16 Float32 Float64 Int Int32 Int64 Matrix
                    Number Real Set String Tuple UInt Vector;
                Boolean: true false;
                Constant: nothing missing Inf NaN pi;
                Builtin: println print show length size zeros ones fill sum map filter collect
                    enumerate eachindex push rand sqrt sin cos;
            ),
            R => words!(word;
                Keyword: if else repeat while function for in next break return;
                Boolean: TRUE FALSE;
                Constant: NULL Inf NaN NA NA_integer_ NA_real_ NA_complex_ NA_character_;
                Builtin: c list vector matrix array factor library require source print cat
                    paste length names dim nrow ncol seq rep sum min max mean median abs log
                    sqrt sample sort unique subset merge apply lapply sapply plot summary;
            ),
            Matlab => words!(word;
                Keyword: break case catch classdef continue else elseif end for function global
                    if otherwise parfor persistent return spmd switch try while methods
                    properties events enumeration arguments;
                Boolean: true false;
                Constant: pi Inf NaN eps;
                Builtin: zeros ones eye length size reshape sum mean max min sin cos sqrt abs
                    plot figure disp fprintf input load save clear clc hold;
            ),
            Fortran => words!(word;
                Keyword: program module use implicit none intent in out inout function subroutine
                    result contains call data dimension allocatable allocate deallocate parameter
                    public private end do while concurrent if then else elseif endif select case
                    default where interface type class return stop cycle exit continue read write
                    print open close format go to save common block;
                Type: integer real double precision character logical complex;
                Boolean: true false;
                Builtin: abs sqrt sin cos log exp min max sum product dot_product matmul size shape;
            ),
            Lean => words!(word;
                Keyword: theorem lemma example def abbrev by where match with if then else let
                    have show suffices from do return for in inductive structure deriving
                    extends variable variables universe universes axiom import namespace
                    section end open instance class macro syntax notation private protected;
                Type: Type Prop Nat Int Float String Char Bool List Option Array Unit;
                Boolean: true false;
                Constant: none;
                Builtin: some rfl exact intro intros apply simp rewrite rw decide cases
                    induction constructor refine assumption trivial contradiction;
            ),
            Gleam => words!(word;
                Keyword: pub fn let assert case if type opaque const use as import todo panic
                    echo external;
                Type: Int Float String Bool BitArray List Result Nil;
                Boolean: True False;
                Builtin: Ok Error;
            ),
            Haskell => words!(word;
                Keyword: as case class data default deriving do else family forall foreign hiding
                    if import in infix infixl infixr instance let module newtype of qualified
                    then type where;
                Type: Bool Char Double Either Float IO Int Integer Maybe Monad Functor String
                    Show Read Eq Ord Applicative Foldable;
                Boolean: True False;
                Constant: Nothing otherwise;
                Builtin: Just Left Right fmap map filter foldr foldl pure return print putStrLn
                    show read head tail length concat zip take drop error undefined;
            ),
            Elm => words!(word;
                Keyword: module import exposing as type alias port if then else case of let in
                    infix effect where;
                Boolean: True False;
                Type: Bool Int Float String Char List Maybe Result Cmd Sub Html Program;
                Constant: Nothing;
                Builtin: Just Ok Err identity always never compare toFloat round floor ceiling;
            ),
            OCaml => words!(word;
                Keyword: and as assert begin class constraint do done downto else end exception
                    external for fun function functor if in include inherit initializer lazy let
                    match method module mutable new nonrec object of open or private rec sig
                    struct then to try type val virtual when while with;
                Operator: mod land lor lxor lsl lsr asr;
                Type: int float char string bool unit list option array result;
                Boolean: true false;
                Constant: None;
                Builtin: Some Ok Error print_endline print_string failwith raise ignore ref fst snd;
            ),
            Erlang => words!(word;
                Keyword: after begin case catch cond end fun if let maybe of receive try when
                    module export import record behaviour define include spec callback;
                Operator: andalso orelse and or not xor div rem band bor bxor bsl bsr;
                Boolean: true false;
                Constant: ok error undefined;
                Builtin: spawn spawn_link self exit throw is_atom is_list is_integer length
                    element hd tl list_to_binary binary_to_list tuple_size;
            ),
            Elixir => words!(word;
                Keyword: after alias case catch cond def defmodule defp defmacro defprotocol
                    defimpl defstruct defdelegate do else end fn for if import in quote raise
                    receive require rescue try unless unquote use when with;
                Operator: and or not;
                Boolean: true false;
                Constant: nil __MODULE__ __ENV__;
                Builtin: inspect is_atom is_binary is_map is_list length hd tl elem spawn send
                    self to_string sigil_i;
                Namespace: Enum IO Kernel Map String List Stream;
            ),
            Clojure => words!(word;
                Keyword: def defn defmacro defonce fn let letfn if when cond case do
                    loop recur try catch finally throw new set ns require import
                    binding doseq dotimes for and or not;
                Boolean: true false;
                Constant: nil;
                Builtin: println print str list vector first last rest next count nth
                    get assoc dissoc conj into merge apply map mapcat filter reduce range take
                    drop some every atom deref future comp partial identity;
            ),
            Lisp | Scheme | Racket => words!(word;
                Keyword: define lambda let begin cond case if or and not do else quote
                    quasiquote unquote when unless;
                Builtin: display write read newline cons list append car cdr cadr assoc
                    length map apply vector reverse member string equal;
            )
            .or_else(|| match self {
                Lisp => words!(word;
                    Keyword: defun defmacro defvar defparameter defconstant defclass defmethod
                        setq setf progn loop block return catch throw labels flet;
                    Constant: nil t;
                    Builtin: format print funcall mapcar;
                ),
                Racket => words!(word;
                    Keyword: require provide module struct match for syntax local;
                    Builtin: displayln printf hash foldl foldr filter;
                ),
                _ => None,
            }),
            Prolog => words!(word;
                Keyword: module dynamic multifile discontiguous initialization use_module;
                Operator: is mod div rem not;
                Boolean: true false;
                Builtin: fail repeat once call cut halt write writeln read nl findall bagof setof
                    member append length assert assertz retract atom var nonvar integer;
            ),
            Ada => words!(word;
                Keyword: abort abs abstract accept access aliased all and array at begin body
                    case constant declare delay delta digits do else elsif end entry exception
                    exit for function generic goto if in is limited loop mod new not of or others
                    out package pragma private procedure raise range record rem renames return
                    reverse select separate subtype tagged task then type use when while with xor;
                Type: integer natural positive boolean character string float duration;
                Constant: null;
                Boolean: true false;
                Builtin: put_line get_line put get;
            ),
            Pascal => words!(word;
                Keyword: absolute abstract and array as asm begin case class const constructor
                    destructor div do downto else end except exit file finally for function goto
                    if implementation in inherited interface is label mod object of or override
                    packed private procedure program property protected public record repeat set
                    then to try type unit until uses var virtual while with xor;
                Boolean: true false;
                Type: integer byte boolean char double real longint string word pointer;
                Constant: nil;
                Builtin: write writeln read readln inc dec length ord chr;
            ),
            Shell | Bash | Zsh => words!(word;
                Keyword: if then elif else fi case in esac for do done while until time function
                    select coproc;
                Boolean: true false;
                Builtin: alias bg break builtin cd command continue declare echo eval exec exit
                    export fg getopts hash jobs kill let local printf pwd read readonly
                    return set shift source test trap type typeset ulimit umask unalias unset wait;
            )
            .or_else(|| match self {
                Bash => words!(word;
                    Builtin: bind caller compgen complete disown enable help history logout
                        mapfile popd pushd readarray shopt;
                ),
                Zsh => words!(word;
                    Keyword: repeat foreach end;
                    Builtin: autoload bindkey compdef emulate print setopt unsetopt zle zmodload;
                ),
                _ => None,
            }),
            Fish => words!(word;
                Keyword: and begin break case continue else end for function if in not or return
                    switch while;
                Boolean: true false;
                Builtin: alias bind builtin cd command complete contains count echo emit eval
                    exec exit functions math printf read set source status string test type;
            ),
            PowerShell => words!(word;
                Keyword: begin break catch class continue data define do dynamicparam else elseif
                    end enum exit filter finally for foreach from function if in param process
                    return switch throw trap try until using var while workflow;
                Type: string int long double char bool hashtable array object datetime scriptblock;
                Builtin: echo dir ls cd pwd write get set select where sort;
            ),
            Batch => words!(word;
                Keyword: if else for in do goto call shift exit not errorlevel defined exist;
                Builtin: echo rem start set setlocal endlocal pause cd dir copy move del mkdir
                    rmdir type cls pushd popd title path prompt;
            ),
            Awk => words!(word;
                Keyword: BEGIN END if else while do for in break continue next nextfile exit
                    function return delete;
                Builtin: print printf getline close fflush split index length substr match
                    sub gsub sprintf tolower toupper int rand sqrt system;
                Variable: ARGC ARGV ENVIRON FILENAME FNR FS NF NR OFS ORS RS RSTART RLENGTH;
            ),
            Makefile => words!(word;
                Keyword: include define endef ifdef ifndef ifeq ifneq else endif override export
                    unexport private vpath undefine;
                Builtin: shell wildcard patsubst subst strip findstring filter sort word words
                    dir notdir suffix basename addprefix addsuffix join abspath realpath
                    foreach call eval value origin flavor error warning info;
                Constant: PHONY DEFAULT PRECIOUS SILENT SUFFIXES;
            ),
            CMake => words!(word;
                Keyword: if elseif else endif while endwhile foreach endforeach function
                    endfunction macro endmacro block endblock return break continue;
                Operator: and or not equal strequal less greater defined exists target matches;
                Boolean: true false on off yes no;
                Builtin: cmake_minimum_required project option set unset message include
                    find_package file list string add_library add_executable add_subdirectory
                    include_directories target_compile_definitions target_compile_options
                    target_include_directories target_link_libraries install add_test enable_testing;
            ),
            Dockerfile => words!(word;
                Keyword: from as run cmd label maintainer expose env add copy entrypoint
                    volume user workdir arg onbuild stopsignal healthcheck shell;
            ),
            Nix => words!(word;
                Keyword: let in with rec inherit if then else assert or;
                Boolean: true false;
                Constant: null;
                Builtin: builtins import derivation abort throw map removeAttrs baseNameOf
                    dirOf toString fetchTarball;
            ),
            Terraform => words!(word;
                Keyword: terraform resource module data variable output provider locals dynamic
                    content lifecycle provisioner connection backend for in if;
                Boolean: true false;
                Constant: null;
                Type: list map object tuple string number bool set any;
                Builtin: count for_each depends_on var local path each self lookup concat
                    format length file join merge sensitive templatefile toset;
            ),
            Json | Jsonc | Graphql => words!(word;
                Boolean: true false;
                Constant: null;
            )
            .or_else(|| match self {
                Graphql => words!(word;
                    Keyword: query mutation subscription fragment on schema type input interface
                        enum implements union scalar directive extend repeatable;
                    Type: String Boolean Int Float ID;
                ),
                Jsonc => words!(word; Constant: NaN Infinity;),
                _ => None,
            }),
            Yaml | Ini => words!(word;
                Boolean: true false yes no on off;
                Constant: null;
            ),
            Ron => words!(word;
                Boolean: true false;
                Constant: None inf NaN;
                Builtin: Some;
            ),
            Toml => words!(word; Boolean: true false; Constant: inf nan;),
            Dotenv => words!(word; Keyword: export;),
            Css | Scss | Sass | Less => words!(word;
                Keyword: important inherit initial unset revert none auto normal block inline
                    flex grid relative absolute fixed sticky hidden solid dashed transparent
                    media supports keyframes import charset layer container font face;
                Builtin: rgb rgba hsl hsla lab lch oklab oklch var calc clamp attr min max
                    repeat url counter translate rotate scale cubic;
            )
            .or_else(|| match self {
                Scss | Sass => words!(word;
                    Keyword: mixin include extend use forward function return if else each for
                        from through while debug warn error content;
                    Boolean: true false;
                    Constant: null;
                ),
                Less => words!(word; Keyword: when not and plugin;),
                _ => None,
            }),
            Latex => words!(word;
                Keyword: documentclass usepackage begin end newcommand renewcommand def input
                    include label ref cite title author date maketitle section subsection chapter
                    paragraph item textbf textit emph caption footnote;
                Builtin: frac sqrt sum prod int lim sin cos alpha beta gamma delta theta pi
                    left right mathrm mathbb includegraphics;
            ),
            Sql => sql(word),
            Protobuf | Thrift => words!(word;
                Keyword: namespace import include package option message enum service rpc returns
                    stream oneof map optional required repeated reserved syntax extend extensions
                    public weak struct union typedef const exception throws oneway;
                Type: bool byte i16 i32 i64 double float int32 int64 uint32 uint64 sint32 sint64
                    fixed32 fixed64 sfixed32 sfixed64 string bytes binary list set void;
                Boolean: true false;
            ),
            Solidity => words!(word;
                Keyword: contract library interface pragma solidity import function constructor
                    payable pure view modifier event indexed emit mapping storage memory calldata
                    external internal public private virtual override returns return require
                    revert assert error if else for while do break continue try catch new struct
                    enum using is constant immutable unchecked assembly;
                Type: uint int uint8 uint16 uint32 uint64 uint128 uint256 int256 bytes bytes32
                    string address bool;
                Boolean: true false;
                Builtin: msg tx block abi keccak256 sha256 ecrecover selfdestruct gasleft;
            ),
            Glsl | Hlsl | Wgsl => shader(self, word),
            Verilog | SystemVerilog => words!(word;
                Keyword: module endmodule input output inout assign always begin end case endcase
                    default if else for while initial generate endgenerate posedge negedge or
                    function endfunction task endtask parameter localparam defparam;
                Type: wire reg integer real signed unsigned time genvar;
                Builtin: and nor nand xor xnor buf not;
            )
            .or_else(|| match self {
                SystemVerilog => words!(word;
                    Keyword: always_comb always_ff always_latch interface endinterface modport
                        package endpackage class endclass virtual typedef import return unique
                        priority foreach property endproperty assert;
                    Type: logic bit byte int longint shortint enum struct union string;
                ),
                _ => None,
            }),
            Vhdl => words!(word;
                Keyword: entity architecture signal variable port generic component process
                    begin end is of library use if then elsif else case when others loop for
                    while to downto in out inout type subtype function procedure return wait
                    rising_edge falling_edge constant generate;
                Type: std_logic std_logic_vector bit bit_vector integer natural boolean signed unsigned;
                Boolean: true false;
                Operator: and or xor not nand nor mod;
            ),
            Assembly => words!(word;
                Keyword: section segment global extern public proc endp align bits equ db dw dd dq
                    byte word dword qword ptr offset;
                Builtin: mov movzx movsx movsxd lea push pop add adc sub sbb mul imul div idiv
                    inc dec neg and or xor not shl shr sar sal rol ror cmp test jmp jz jnz je jne
                    jl jle jg jge ja jb call ret int syscall nop leave loop ldr str bl b br;
                Variable: eax ebx ecx edx esi edi ebp esp rax rbx rcx rdx rsi rdi rsp rbp rip
                    ax bx cx dx ah al bh ch cl dh dl r8 r9 r10 r11 r12 r13 r14 r15;
            ),
            Wat => words!(word;
                Keyword: module func type param result local global memory table elem data
                    start import export mut block loop if then else end br br_if br_table
                    return call call_indirect drop select unreachable nop;
                Type: i32 i64 f32 f64 v128 funcref externref;
                Builtin: const get set tee load store add sub mul div_s div_u eq;
            ),
            Gdscript => words!(word;
                Keyword: extends class class_name func var const signal enum if elif else for in
                    while match break continue pass return static await preload load super self
                    is as and or not;
                Type: int float bool String Array Dictionary Vector2 Vector3 Node Node2D Node3D
                    Color Callable Resource;
                Boolean: true false;
                Constant: null PI TAU INF NAN;
                Builtin: print push_error assert range len clamp lerp abs min max;
            ),
            Haxe => words!(word;
                Keyword: abstract break case cast catch class continue default do dynamic else
                    enum extends extern final for from function if implements import in inline
                    interface macro new operator override package private public return static
                    super switch this throw to try typedef untyped using var while;
                Type: Int Float Bool String Array Dynamic Void Null Map;
                Boolean: true false;
                Constant: null;
                Builtin: trace;
            ),
            Qml => words!(word;
                Keyword: property signal import readonly alias required component default;
                Type: Item Rectangle Text Image MouseArea Row Column Window ListView;
            )
            .or_else(|| js(word)),
            XQuery => words!(word;
                Keyword: xquery version declare namespace function variable for in let where order
                    by ascending descending return if then else some every satisfies element
                    attribute node text import module as typeswitch case default;
                Operator: and or eq ne gt ge lt le div mod union intersect except;
                Builtin: count string contains concat distinct normalize sum avg empty exists;
            ),
            Cobol => words!(word;
                Keyword: identification environment data procedure division program section
                    working storage linkage file select assign organization record pic picture
                    value occurs redefines move to from perform until varying display accept
                    if else end stop run compute add subtract multiply divide call using
                    evaluate when other read write open close go exit;
                Constant: spaces zeros zero high low;
            ),
            Plain | Diff | Markdown | Html | Xml | Vue | Svelte => None,
        }
    }
}

fn c(word: &str) -> Option<Kind> {
    words!(word;
        Keyword: auto break case const continue default do else enum extern for goto if inline
            register restrict return sizeof static struct switch typedef union volatile while
            alignas alignof constexpr static_assert thread_local typeof typeof_unqual
            _Alignas _Alignof _Atomic _Generic _Noreturn _Static_assert _Thread_local;
        Type: void char short int long float double signed unsigned bool _Bool _Complex _BitInt
            size_t ssize_t ptrdiff_t intptr_t uintptr_t int8_t int16_t int32_t int64_t
            uint8_t uint16_t uint32_t uint64_t FILE wchar_t va_list time_t;
        Boolean: true false;
        Constant: NULL nullptr EOF EXIT_SUCCESS EXIT_FAILURE RAND_MAX INT_MAX INT_MIN
            __FILE__ __LINE__ __func__ __DATE__ __TIME__;
        Builtin: printf fprintf sprintf snprintf scanf sscanf puts putchar getchar fgets
            fopen fclose fread fwrite malloc calloc realloc free memset memcpy memmove
            memcmp strlen strcmp strcpy strncpy strcat strchr strstr strdup abort exit
            atoi strtol qsort bsearch rand srand assert perror sqrt sin cos pow;
    )
}

fn cpp(word: &str) -> Option<Kind> {
    words!(word;
        Keyword: asm catch class concept consteval constinit const_cast co_await co_return
            co_yield decltype delete dynamic_cast explicit export final friend
            mutable namespace new noexcept operator override private protected public
            reinterpret_cast requires static_cast template this throw try typeid typename
            using virtual;
        Operator: and and_eq bitand bitor compl not not_eq or or_eq xor xor_eq;
        Type: char8_t char16_t char32_t string string_view wstring vector map set unordered_map
            unordered_set span array pair tuple unique_ptr shared_ptr weak_ptr optional variant
            exception iterator size_type;
        Namespace: std;
        Builtin: cout cin cerr endl move forward make_unique make_shared swap begin end sort;
    )
    .or_else(|| c(word))
}

fn java(word: &str) -> Option<Kind> {
    words!(word;
        Keyword: abstract assert break case catch class const continue default do else enum
            extends final finally for goto if implements import instanceof interface native new
            package private protected public return static strictfp super switch synchronized
            this throw throws transient try volatile while module open opens exports requires
            transitive provides uses to with var record sealed permits yield;
        Type: boolean byte char double float int long short void String Object Integer Double
            Float Boolean Character Long Short Byte Number List Set Map ArrayList HashMap
            Optional Stream Throwable Exception RuntimeException;
        Boolean: true false;
        Constant: null;
        Builtin: System Math Thread Objects Arrays Collections;
    )
}

fn js(word: &str) -> Option<Kind> {
    words!(word;
        Keyword: as async await break case catch class const continue debugger default delete
            do else export extends finally for from function get if import in instanceof
            let new of return set static super switch this throw try typeof var void while
            with yield;
        Boolean: true false;
        Constant: null undefined NaN Infinity;
        Builtin: console window document globalThis fetch navigator process require module
            exports parseInt parseFloat isNaN isFinite eval encodeURI decodeURI
            encodeURIComponent decodeURIComponent setTimeout clearTimeout setInterval
            clearInterval requestAnimationFrame queueMicrotask structuredClone alert prompt
            Object Array Boolean Number BigInt String Symbol Date Error TypeError Math JSON
            Map Set WeakMap WeakSet Promise RegExp Proxy Reflect ArrayBuffer Uint8Array
            Int32Array Float32Array URL URLSearchParams Buffer;
    )
}

fn python(word: &str) -> Option<Kind> {
    words!(word;
        Keyword: as assert async await break class continue def del elif else except finally
            for from global if import lambda nonlocal pass raise return try while with yield
            match case;
        Operator: and in is not or;
        Boolean: True False;
        Constant: None Ellipsis NotImplemented __debug__ __name__ __file__;
        Type: bool bytearray bytes complex dict float frozenset int list memoryview object
            range set slice str tuple type Exception BaseException RuntimeError ValueError
            TypeError KeyError IndexError AttributeError ImportError OSError StopIteration;
        Builtin: abs aiter all any anext ascii bin breakpoint callable chr classmethod compile
            delattr dir divmod enumerate eval exec filter format getattr globals hasattr hash
            help hex id input isinstance issubclass iter len locals map max min next oct open
            ord pow print property repr reversed round setattr sorted staticmethod sum super
            vars zip __import__;
    )
}

fn sql(word: &str) -> Option<Kind> {
    words!(word;
        Keyword: add all alter analyze any as asc authorization begin between by cascade case
            cast check collate column commit conflict constraint create cross cube current
            database declare default delete desc distinct do drop else end except exists explain
            fetch first following for foreign from full function grant group grouping having
            if ignore index inner insert intersect into join key last lateral left like ilike
            limit materialized merge natural next nulls offset on only order outer over
            partition preceding primary procedure range recursive references replace
            restrict returning revoke right rollback rollup row rows schema select set
            some table temporary then transaction trigger truncate unbounded union unique
            update use using values view when where window with within;
        Operator: and or not in is glob regexp similar;
        Boolean: true false;
        Constant: null current_date current_time current_timestamp current_user;
        Type: bigint bigserial binary bit blob bool boolean bytea char character clob date
            datetime decimal double float int integer interval json jsonb money nchar
            numeric nvarchar precision real serial smallint text time timestamp timestamptz
            uuid varchar varying;
        Builtin: abs any_value avg ceil coalesce concat count dense_rank extract floor greatest
            group_concat lag lead least length lower ltrim max min now nullif rank round
            row_number rtrim string_agg substr substring sum trim upper;
    )
}

fn shader(language: Language, word: &str) -> Option<Kind> {
    words!(word;
        Keyword: if else for while switch case default break continue return discard struct
            const uniform;
        Boolean: true false;
        Type: bool vec2 vec3 vec4;
        Builtin: abs clamp cos cross dot exp floor fract length log max min mix normalize
            pow reflect refract sin smoothstep sqrt step tan transpose;
    )
    .or_else(|| match language {
        Language::Glsl => words!(word;
            Keyword: attribute varying in out inout layout buffer shared highp mediump lowp
                precision flat smooth centroid readonly writeonly;
            Type: void int float uint double ivec2 ivec3 ivec4 uvec2 uvec3 uvec4 bvec2
                bvec3 bvec4 mat2 mat3 mat4 sampler2D samplerCube;
            Builtin: texture textureLod texelFetch dFdx dFdy gl_Position gl_FragColor
                gl_FragCoord gl_VertexID;
        ),
        Language::Hlsl => words!(word;
            Keyword: in out inout cbuffer tbuffer static register groupshared technique pass;
            Type: int uint void float float2 float3 float4 float3x3 float4x4 half half2
                half3 half4 Texture2D SamplerState;
            Builtin: mul saturate lerp frac tex2D ddx ddy;
        ),
        _ => words!(word;
            Keyword: enable alias fn var let loop continuing override requires storage
                workgroup read write read_write private;
            Type: f16 f32 i32 u32 mat2x2 mat3x3 mat4x4 array atomic ptr sampler texture_2d;
            Attribute: group binding builtin location vertex fragment compute workgroup_size;
            Builtin: textureSample textureLoad textureStore arrayLength workgroupBarrier;
        ),
    })
}
