//! `project.godot`: its singleton autoloads are global names, and the file is
//! the module that imports the main scene.
//!
//! An autoload is a `Class` that imports its script and also `extends` the
//! script class, so a call through the autoload name (`Game.start()`) reaches
//! the script's members through the index's ancestor walk. The script class is
//! named after the file stem; a script that declares a different
//! `class_name` is not reached that way. Paths stay `res://` paths, which the
//! index roots at this file's own directory.

use mct_core::{
    Location, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolKind, SymbolRecord,
    SymbolRelation,
};

fn section<'a>(contents: &'a str, name: &'static str) -> impl Iterator<Item = (usize, &'a str)> {
    contents
        .lines()
        .enumerate()
        .skip_while(move |(_, line)| line.trim() != name)
        .skip(1)
        .take_while(|(_, line)| !line.trim_start().starts_with('['))
}

/// The text between a value's double quotes, when it has no escapes.
fn quoted(value: &str) -> Option<&str> {
    let inner = value.strip_prefix('"')?.strip_suffix('"')?;
    (!inner.contains(['"', '\\'])).then_some(inner)
}

fn relate(
    parsed: &mut ParsedFile,
    from: u32,
    kind: RelationKind,
    to_name: &str,
    target_kind: SymbolKind,
    path: Option<String>,
) {
    parsed.relation_targets.push(RelationTarget {
        relation: parsed.relations.len(),
        path,
        kind: Some(target_kind),
        ..Default::default()
    });
    parsed.relations.push(SymbolRelation {
        from,
        to_name: to_name.into(),
        kind,
        location: Location {
            end_line: None,
            ..parsed.symbols[from as usize].location
        },
    });
}

/// The settings file as symbols: its autoloads, and the file itself as the
/// module that imports the main scene, when it names one.
pub(crate) fn parse(file: &SourceFile) -> ParsedFile {
    let mut parsed = autoloads(&file.contents);
    let scene = section(&file.contents, "[application]").find_map(|(line, text)| {
        let (key, value) = text.split_once('=')?;
        let value = (key.trim() == "run/main_scene").then(|| quoted(value.trim()))??;
        Some((line as u32 + 1, value))
    });
    let Some((line, scene)) = scene else {
        return parsed;
    };
    let path = crate::resource::resource_path(scene);
    if path.is_none() && !crate::is_uid(scene) {
        return parsed;
    }
    let id = parsed.symbols.len() as u32;
    parsed.symbols.push(SymbolRecord {
        id,
        name: crate::basename(&file.relative_path).into(),
        kind: SymbolKind::Module,
        location: Location {
            line: 1,
            column: 1,
            byte_len: file.contents.len() as u32,
            end_line: Some(file.contents.lines().count() as u32),
        },
        parent: None,
        level: None,
    });
    relate(
        &mut parsed,
        id,
        RelationKind::Imports,
        path.map_or(scene, crate::basename),
        SymbolKind::Module,
        path.map(Into::into),
    );
    if let Some(relation) = parsed.relations.last_mut() {
        relation.location.line = line;
        relation.location.byte_len = "run/main_scene".len() as u32;
    }
    parsed
}

/// Globally named autoloads are the ones with a leading `*`.
fn autoloads(contents: &str) -> ParsedFile {
    let mut parsed = ParsedFile::default();
    for (line_number, line) in section(contents, "[autoload]") {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() || !name.chars().all(|ch| ch.is_alphanumeric() || ch == '_') {
            continue;
        }
        let Some(target) = quoted(value.trim()).and_then(|v| v.strip_prefix('*')) else {
            continue;
        };
        let resource = target.strip_prefix("res://");
        let safe = resource.is_some_and(|resource| {
            resource
                .split('/')
                .all(|part| !matches!(part, "" | "." | ".."))
        });
        if !safe && !crate::is_uid(target) {
            continue;
        }
        let line = line_number as u32 + 1;
        let id = parsed.symbols.len() as u32;
        let location = Location {
            line,
            column: 1,
            byte_len: name.len() as u32,
            end_line: Some(line),
        };
        parsed.symbols.push(SymbolRecord {
            id,
            name: name.into(),
            kind: SymbolKind::Class,
            location,
            parent: None,
            level: None,
        });
        let Some(resource) = resource else {
            // Godot 4.4 and later write the uid: only the file is known.
            relate(
                &mut parsed,
                id,
                RelationKind::Imports,
                target,
                SymbolKind::Module,
                None,
            );
            continue;
        };
        if !resource.ends_with(".gd") {
            // A scene autoload is a global name with no script class.
            continue;
        }
        for (kind, to_name, target_kind) in [
            (
                RelationKind::Imports,
                crate::basename(resource),
                SymbolKind::Module,
            ),
            (
                RelationKind::Extends,
                crate::script_class_name(resource),
                SymbolKind::Class,
            ),
        ] {
            relate(
                &mut parsed,
                id,
                kind,
                to_name,
                target_kind,
                Some(target.into()),
            );
        }
    }
    parsed
}
