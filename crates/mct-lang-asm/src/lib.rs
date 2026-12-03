//! `LanguageParser` implementation for assembly, via `tree-sitter-asm`.
//!
//! - A global label is a `Function`, or a `Variable` when the next statement
//!   is a data definition (`.long`, `.asciz`, `db`, `resb`, …). Local labels
//!   (`.L1`, `.done`, `1:`) are not symbols.
//! - `.macro name` is a `Function`; `name equ value` and `.equ name` are
//!   `Constant`s. `.include "f"` is an `Imports` of the path.
//! - `call`, `bl`, `blx`, `jal` and `bsr` record a `Calls` relation from the
//!   enclosing label (or macro, or the file module before the first label) to
//!   the target; an x86 `jmp` or `jcc` to a global label records a
//!   `References` relation.
//!
//! The grammar covers a subset of GNU and Intel syntax. Anything it cannot
//! parse (`%include`, `label: instruction` on one line, `.equ A, 1`, `.macro`
//! parameters, `*%reg` operands, `@PLT`) is a syntax error for the whole file.

use std::borrow::Cow;

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolId, SymbolKind,
};
use mct_tree_sitter::{location, module_location, module_name, parse_tree, ParseBuilder};
use tree_sitter::Node;

pub struct AsmParser;

impl LanguageParser for AsmParser {
    fn language_id(&self) -> &'static str {
        "asm"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["asm", "s", "S"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let source = SourceFile {
            relative_path: file.relative_path.clone(),
            contents: start_with_a_statement(&file.contents).into_owned(),
        };
        let tree = parse_tree(&tree_sitter_asm::LANGUAGE.into(), &source)?;
        let root = tree.root_node();
        let mut out = ParseBuilder::new();
        let module = out.push_symbol(
            module_name(&file.relative_path, &[".asm", ".s", ".S"]),
            SymbolKind::Module,
            module_location(root),
            None,
        );
        let mut walker = Walker {
            source: &source.contents,
            out,
            owner: module,
            macro_end_owner: None,
        };
        let mut cursor = root.walk();
        let statements: Vec<Node> = root
            .named_children(&mut cursor)
            .filter(|node| !node.kind().ends_with("comment"))
            .collect();
        for (index, statement) in statements.iter().enumerate() {
            walker.statement(*statement, statements.get(index + 1).copied());
        }
        Ok(walker.out.finish())
    }
}

struct Walker<'a> {
    source: &'a str,
    out: ParseBuilder,
    /// The label, macro or file module the next statement belongs to.
    owner: SymbolId,
    /// The owner to restore at `.endm`, while inside a macro.
    macro_end_owner: Option<SymbolId>,
}

impl<'a> Walker<'a> {
    fn text(&self, node: Node) -> &'a str {
        node.utf8_text(self.source.as_bytes()).unwrap_or_default()
    }

    fn statement(&mut self, node: Node<'a>, next: Option<Node<'a>>) {
        match node.kind() {
            "label" => self.label(node, next),
            "meta" => self.directive(node),
            "instruction" => self.instruction(node),
            _ => {}
        }
    }

    fn label(&mut self, node: Node<'a>, next: Option<Node<'a>>) {
        let Some(name) = node.named_child(0) else {
            return;
        };
        let name = self.text(name).trim_end_matches(':');
        if is_local(name) {
            return;
        }
        let kind = if next.is_some_and(|next| self.is_data(next)) {
            SymbolKind::Variable
        } else {
            SymbolKind::Function
        };
        let id = self
            .out
            .push_symbol(name.to_string(), kind, location(node), None);
        if kind == SymbolKind::Function && self.macro_end_owner.is_none() {
            self.owner = id;
        }
    }

    /// A data directive or definition: the label before it names data.
    fn is_data(&self, node: Node) -> bool {
        let Some(kind) = node.child_by_field_name("kind") else {
            return false;
        };
        let word = self.text(kind).to_ascii_lowercase();
        match node.kind() {
            "meta" => matches!(
                word.as_str(),
                ".byte"
                    | ".word"
                    | ".long"
                    | ".quad"
                    | ".short"
                    | ".int"
                    | ".hword"
                    | ".dword"
                    | ".ascii"
                    | ".asciz"
                    | ".string"
                    | ".space"
                    | ".zero"
                    | ".skip"
                    | ".fill"
                    | ".float"
                    | ".double"
                    | ".octa"
                    | ".comm"
                    | ".lcomm"
            ),
            "instruction" => matches!(
                word.as_str(),
                "db" | "dw" | "dd" | "dq" | "dt" | "resb" | "resw" | "resd" | "resq" | "rest"
            ),
            _ => false,
        }
    }

    fn directive(&mut self, node: Node<'a>) {
        let Some(kind) = node.child_by_field_name("kind") else {
            return;
        };
        let directive = self.text(kind).to_ascii_lowercase();
        let argument = {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .find(|child| child.id() != kind.id());
            found
        };
        let Some(argument) = argument else {
            if directive == ".endm" {
                if let Some(owner) = self.macro_end_owner.take() {
                    self.owner = owner;
                }
            }
            return;
        };
        match directive.as_str() {
            ".include" => {
                let path = self.text(argument).trim_matches(['"', '\'']);
                self.out.push_relation(
                    self.owner,
                    RelationKind::Imports,
                    path.to_string(),
                    location(node),
                );
            }
            ".macro" => {
                let id = self.out.push_symbol(
                    self.text(argument).to_string(),
                    SymbolKind::Function,
                    location(node),
                    None,
                );
                self.macro_end_owner = Some(self.owner);
                self.owner = id;
            }
            ".equ" | ".equiv" | ".set" => {
                self.out.push_symbol(
                    self.text(argument).to_string(),
                    SymbolKind::Constant,
                    location(node),
                    None,
                );
            }
            _ => {}
        }
    }

    fn instruction(&mut self, node: Node<'a>) {
        let Some(kind) = node.child_by_field_name("kind") else {
            return;
        };
        let mnemonic = self.text(kind).to_ascii_lowercase();
        let operands: Vec<Node<'a>> = {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .filter(|child| child.id() != kind.id())
                .collect();
            found
        };
        // `NAME equ value`: a NASM constant.
        if operands
            .first()
            .is_some_and(|operand| self.text(*operand).eq_ignore_ascii_case("equ"))
        {
            self.out.push_symbol(
                self.text(kind).to_string(),
                SymbolKind::Constant,
                location(node),
                None,
            );
            return;
        }
        let relation = match mnemonic.as_str() {
            "call" | "callq" | "bl" | "blx" | "jal" | "bsr" | "lcall" => RelationKind::Calls,
            "jmp" | "jmpq" => RelationKind::References,
            m if is_conditional_jump(m) => RelationKind::References,
            _ => return,
        };
        let Some(target) = operands.first().map(|operand| self.text(*operand)) else {
            return;
        };
        if !is_identifier(target) || (relation == RelationKind::References && is_local(target)) {
            return;
        }
        self.out
            .push_relation(self.owner, relation, target.to_string(), location(node));
    }
}

/// `.L1`, `.done` and numeric labels are local to a function.
fn is_local(name: &str) -> bool {
    name.starts_with('.') || name.chars().all(|c| c.is_ascii_digit())
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || matches!(first, '_' | '.' | '$'))
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$'))
}

/// x86 `jcc`: `je`, `jne`, `jle`, `jnz`, … (not RISC-V `jal`/`jalr`).
fn is_conditional_jump(mnemonic: &str) -> bool {
    mnemonic.len() >= 2
        && mnemonic.starts_with('j')
        && !matches!(mnemonic, "jal" | "jalr")
        && mnemonic.chars().all(|c| c.is_ascii_alphabetic())
}

/// The grammar reports a syntax error when the first line is blank or only a
/// comment. That line is replaced by a `nop`, which defines nothing, so every
/// other line keeps its number.
fn start_with_a_statement(source: &str) -> Cow<'_, str> {
    let end = source.find('\n').unwrap_or(source.len());
    let first = source[..end].trim();
    let is_comment = first.starts_with(';')
        || first.starts_with('#')
        || first.starts_with("//")
        || (first.len() >= 4
            && first.starts_with("/*")
            && first.ends_with("*/")
            && !first[2..first.len() - 2].contains("*/"));
    if first.is_empty() || is_comment {
        Cow::Owned(format!("nop{}", &source[end..]))
    } else {
        Cow::Borrowed(source)
    }
}
