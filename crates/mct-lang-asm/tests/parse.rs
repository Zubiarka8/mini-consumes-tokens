#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolKind, SymbolRecord,
};
use mct_lang_asm::AsmParser;

fn parse_as(path: &str, source: &str) -> Result<ParsedFile, ParseError> {
    AsmParser.parse(&SourceFile {
        relative_path: path.to_string(),
        contents: source.to_string(),
    })
}

fn parse(source: &str) -> ParsedFile {
    parse_as("boot/start.s", source).unwrap()
}

fn symbol<'a>(parsed: &'a ParsedFile, name: &str) -> &'a SymbolRecord {
    parsed
        .symbols
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no symbol `{name}` in {:?}", parsed.symbols))
}

fn relations<'a>(parsed: &'a ParsedFile, from: &str, kind: RelationKind) -> Vec<&'a str> {
    let id = symbol(parsed, from).id;
    parsed
        .relations
        .iter()
        .filter(|r| r.from == id && r.kind == kind)
        .map(|r| r.to_name.as_str())
        .collect()
}

const PROGRAM: &str = "\
; entry point
.include \"defs.s\"
        .global _start
        .section .text
BUFSZ   equ 64
.equ LIMIT
msg:
        .asciz \"hi\"
table:
        .long 5
_start:
        mov     rax, 1
        call    helper
        jne     .done
        jmp     helper
.done:
        syscall
helper:
        push    rbp
        call    puts
        bl      printf
        ret
";

#[test]
fn registers_the_assembly_extensions() {
    assert_eq!(AsmParser.language_id(), "asm");
    assert_eq!(AsmParser.file_extensions(), &["asm", "s", "S"]);
}

#[test]
fn global_labels_are_functions_and_data_labels_are_variables() {
    let parsed = parse(PROGRAM);
    for (name, kind) in [
        ("start", SymbolKind::Module),
        ("_start", SymbolKind::Function),
        ("helper", SymbolKind::Function),
        ("msg", SymbolKind::Variable),
        ("table", SymbolKind::Variable),
        ("BUFSZ", SymbolKind::Constant),
        ("LIMIT", SymbolKind::Constant),
    ] {
        assert_eq!(symbol(&parsed, name).kind, kind, "{name}");
    }
}

#[test]
fn local_labels_are_not_symbols() {
    let parsed = parse(PROGRAM);
    assert!(parsed.symbols.iter().all(|s| s.name != ".done"));
}

#[test]
fn calls_belong_to_the_label_they_follow() {
    let parsed = parse(PROGRAM);
    assert_eq!(
        relations(&parsed, "_start", RelationKind::Calls),
        ["helper"]
    );
    assert_eq!(
        relations(&parsed, "helper", RelationKind::Calls),
        ["puts", "printf"]
    );
}

#[test]
fn jumps_to_global_labels_are_references_and_local_jumps_are_not() {
    let parsed = parse(PROGRAM);
    assert_eq!(
        relations(&parsed, "_start", RelationKind::References),
        ["helper"]
    );
}

#[test]
fn include_is_recorded_on_the_module() {
    let parsed = parse(PROGRAM);
    assert_eq!(
        relations(&parsed, "start", RelationKind::Imports),
        ["defs.s"]
    );
}

#[test]
fn a_call_before_any_label_belongs_to_the_file_module() {
    let parsed = parse("  call setup\nmain:\n  ret\n");
    assert_eq!(relations(&parsed, "start", RelationKind::Calls), ["setup"]);
}

#[test]
fn nasm_and_att_files_parse() {
    let nasm = parse_as(
        "boot/boot.asm",
        "section .text\nglobal _start\n_start:\n  mov eax, 1\n  int 0x80\n",
    )
    .unwrap();
    assert_eq!(symbol(&nasm, "boot").kind, SymbolKind::Module);
    assert_eq!(symbol(&nasm, "_start").kind, SymbolKind::Function);
    let att = parse_as("a.S", "main:\n  movl %eax, 8(%rsp)\n  ret\n").unwrap();
    assert_eq!(symbol(&att, "main").kind, SymbolKind::Function);
}

#[test]
fn a_construct_the_grammar_cannot_parse_is_a_syntax_error() {
    let err = parse_as("a.s", "msg: .asciz \"hi\"\n").unwrap_err();
    assert!(matches!(err, ParseError::Syntax { line: 1, .. }));
}

#[test]
fn deeply_nested_input_does_not_overflow_the_stack() {
    let depth = 5_000;
    let source = format!("mov rax, {}1{}\n", "[".repeat(depth), "]".repeat(depth));
    let _ = parse_as("deep.asm", &source);
}

#[test]
fn a_leading_blank_or_comment_line_does_not_fail_the_file() {
    for first in ["", "; header", "# header", "// header", "/* header */"] {
        let parsed = parse_as("a.s", &format!("{first}\nmain:\n  call setup\n")).unwrap();
        assert_eq!(
            relations(&parsed, "main", RelationKind::Calls),
            ["setup"],
            "first line `{first}`"
        );
        assert_eq!(symbol(&parsed, "main").location.line, 2);
    }
}
