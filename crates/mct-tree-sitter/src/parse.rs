//! The parse preamble and the symbol accumulator that every `mct-lang-*`
//! plugin repeated: build a tree for one file or return `ParseError::Syntax`,
//! then collect symbols and relations under file-local ids.

use mct_core::{
    Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolDetail,
    SymbolId, SymbolKind, SymbolRecord, SymbolRelation,
};
use std::collections::HashSet;
use tree_sitter::{Language, Node, Parser, Tree};

use crate::{first_error, push_locals, push_relation, push_symbol, LocalGrammar};

/// Parses `file` with `language` and returns its tree, or a
/// `ParseError::Syntax` naming the first `ERROR`/`MISSING` line. Never
/// panics: an unusable grammar (ABI mismatch) is reported the same way, on
/// line 1, instead of aborting a run over third-party source.
pub fn parse_tree(language: &Language, file: &SourceFile) -> Result<Tree, ParseError> {
    parse_tree_with(language, file, |_, _, tree| tree)
}

/// [`parse_tree`] with one chance to repair a tree before its errors count.
pub fn parse_tree_with(
    language: &Language,
    file: &SourceFile,
    repair: fn(&mut Parser, &str, Tree) -> Tree,
) -> Result<Tree, ParseError> {
    let syntax = |line: u32, message: &str| ParseError::Syntax {
        path: file.relative_path.clone(),
        line,
        message: message.to_string(),
    };
    let mut parser = Parser::new();
    parser
        .set_language(language)
        .map_err(|_| syntax(1, "grammar ABI mismatch"))?;
    let tree = parser
        .parse(&file.contents, None)
        .ok_or_else(|| syntax(1, "tree-sitter produced no parse tree"))?;
    let tree = repair(&mut parser, &file.contents, tree);
    let root = tree.root_node();
    if root.has_error() {
        let line = first_error(root).unwrap_or(root).start_position().row as u32 + 1;
        return Err(syntax(line, "syntax error"));
    }
    Ok(tree)
}

/// Collects the symbols and relations of one file. Ids start at 0 and grow by
/// one per symbol, so a relation's `from` is always a symbol of this file.
#[derive(Default)]
pub struct ParseBuilder {
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    details: Vec<SymbolDetail>,
    next_id: SymbolId,
    targets: Vec<RelationTarget>,
}

impl ParseBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a symbol and returns its file-local id.
    pub fn push_symbol(
        &mut self,
        name: String,
        kind: SymbolKind,
        location: Location,
        parent: Option<String>,
    ) -> SymbolId {
        push_symbol(
            &mut self.symbols,
            &mut self.next_id,
            name,
            kind,
            location,
            parent,
        )
    }

    /// Adds a relation from `from`; an empty `to_name` is dropped.
    pub fn push_relation(
        &mut self,
        from: SymbolId,
        kind: RelationKind,
        to_name: String,
        location: Location,
    ) {
        push_relation(&mut self.relations, from, kind, to_name, location);
    }

    /// The symbols pushed so far, in order.
    pub fn symbols(&self) -> &[SymbolRecord] {
        &self.symbols
    }

    /// How many relations have been kept so far: the index in
    /// [`ParsedFile::relations`] the next kept relation gets, for a
    /// [`mct_core::RelationTarget`] that qualifies it.
    pub fn relation_count(&self) -> usize {
        self.relations.len()
    }

    /// Adds the locals of `body` as variables of the function `function`:
    /// see [`crate::push_locals`].
    pub fn push_locals(
        &mut self,
        body: Node,
        source: &str,
        grammar: &LocalGrammar,
        function: SymbolId,
        excluded: &HashSet<&str>,
    ) {
        push_locals(
            &mut self.symbols,
            &mut self.next_id,
            body,
            source,
            grammar,
            function,
            excluded,
        );
    }

    /// Pushes `function`'s parameters as variables of it (see
    /// [`crate::push_parameters`]), from its details already pushed.
    pub fn push_parameters(&mut self, list: &[Node], source: &str, function: SymbolId) {
        crate::push_parameters(
            &mut self.symbols,
            &mut self.next_id,
            &self.details,
            list,
            source,
            function,
        );
    }

    /// Adds the declaration details of a symbol already pushed.
    pub fn push_detail(&mut self, detail: SymbolDetail) {
        self.details.push(detail);
    }

    /// Qualifies a relation already pushed (see [`Self::relation_count`]).
    pub fn push_target(&mut self, target: RelationTarget) {
        self.targets.push(target);
    }

    pub fn finish(self) -> ParsedFile {
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            symbol_details: self.details,
            relation_targets: self.targets,
            ..Default::default()
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn bash(source: &str) -> SourceFile {
        SourceFile {
            relative_path: "a/run.sh".to_string(),
            contents: source.to_string(),
        }
    }

    fn here() -> Location {
        Location {
            line: 1,
            column: 1,
            byte_len: 1,
            end_line: Some(1),
        }
    }

    #[test]
    fn parse_tree_returns_the_tree_of_valid_source() {
        let tree = parse_tree(&tree_sitter_bash::LANGUAGE.into(), &bash("echo ok\n")).unwrap();
        assert_eq!(tree.root_node().kind(), "program");
    }

    #[test]
    fn parse_tree_reports_the_line_of_the_first_syntax_error() {
        let err = parse_tree(
            &tree_sitter_bash::LANGUAGE.into(),
            &bash("echo a\necho b\nfoo (\necho c\n"),
        )
        .unwrap_err();
        match err {
            ParseError::Syntax { path, line, .. } => {
                assert_eq!(path, "a/run.sh");
                assert!(line >= 3, "error is on or after line 3, got {line}");
            }
            other => panic!("expected a syntax error, got {other:?}"),
        }
    }

    #[test]
    fn builder_numbers_symbols_from_zero_and_drops_empty_relations() {
        let mut builder = ParseBuilder::new();
        let module = builder.push_symbol("m".into(), SymbolKind::Module, here(), None);
        let func = builder.push_symbol("f".into(), SymbolKind::Function, here(), Some("m".into()));
        builder.push_relation(func, RelationKind::Calls, "g".into(), here());
        builder.push_relation(func, RelationKind::Calls, String::new(), here());
        let parsed = builder.finish();
        assert_eq!((module, func), (0, 1));
        assert_eq!(parsed.symbols.len(), 2);
        assert_eq!(parsed.relations.len(), 1);
        assert_eq!(parsed.relations[0].from, func);
        assert_eq!(parsed.relations[0].to_name, "g");
    }
}
