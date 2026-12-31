use std::collections::HashMap;
use std::sync::Arc;

use crate::{LanguageParser, ParseError, ParsedFile, SourceFile};

/// Central lookup from file extension to the [`LanguageParser`] that handles
/// it. This is the only place the indexer and MCP server go to resolve a
/// parser — neither ever matches on language names or extensions directly, so
/// registering a new plugin here is the entire integration surface.
#[derive(Default, Clone)]
pub struct LanguageRegistry {
    by_extension: HashMap<&'static str, Arc<dyn LanguageParser>>,
    /// Parsers that take some files of an extension another one owns.
    shared: HashMap<&'static str, Vec<Arc<dyn LanguageParser>>>,
}

impl LanguageRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a parser for all of its declared [`LanguageParser::file_extensions`].
    ///
    /// # Panics
    /// Panics if an extension is already claimed by another registered parser —
    /// this is a startup-time configuration error, not something that can occur
    /// from indexing arbitrary repo content.
    pub fn register(&mut self, parser: Arc<dyn LanguageParser>) {
        for ext in parser.file_extensions() {
            let previous = self.by_extension.insert(ext, parser.clone());
            assert!(
                previous.is_none(),
                "extension `.{ext}` already registered to language `{}`, cannot also register `{}`",
                previous.map(|p| p.language_id()).unwrap_or_default(),
                parser.language_id(),
            );
        }
        for ext in parser.shared_extensions() {
            self.shared.entry(ext).or_default().push(parser.clone());
        }
    }

    pub fn for_extension(&self, extension: &str) -> Option<&Arc<dyn LanguageParser>> {
        self.by_extension.get(extension)
    }

    pub fn supported_extensions(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.by_extension.keys().copied()
    }

    pub fn language_ids(&self) -> Vec<&'static str> {
        let mut ids: Vec<_> = self
            .by_extension
            .values()
            .map(|p| p.language_id())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// Resolves the parser for `file` and parses it.
    pub fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        self.parse_as(file).1
    }

    /// Parses `file` with the parser that claims its content, else with the
    /// owner of its extension, and says which one it was. A claimed file its
    /// claimant cannot read still goes to the owner: a header can mix both.
    pub fn parse_as(
        &self,
        file: &SourceFile,
    ) -> (
        Option<&Arc<dyn LanguageParser>>,
        Result<ParsedFile, ParseError>,
    ) {
        let extension = file.relative_path.rsplit('.').next().unwrap_or_default();
        let owner = self.for_extension(extension);
        let claimant = self
            .shared
            .get(extension)
            .and_then(|parsers| parsers.iter().find(|parser| parser.claims(file)));
        if let Some(claimant) = claimant {
            let parsed = claimant.parse(file);
            if parsed.is_err() {
                if let Some(Ok(by_owner)) = owner.map(|owner| owner.parse(file)) {
                    return (owner, Ok(by_owner));
                }
            }
            return (Some(claimant), parsed);
        }
        let parsed = match owner {
            Some(parser) => parser.parse(file),
            None => Err(ParseError::UnsupportedExtension {
                extension: extension.to_string(),
            }),
        };
        (owner, parsed)
    }
}
