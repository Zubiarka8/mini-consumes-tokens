//! Deterministic, cross-platform note paths for generated vault content.
//!
//! Notes mirror the source tree: `src/a/lib.rs` becomes
//! `files/src/a/lib.rs.md` and the directory `src/a` becomes
//! `directories/src/a.md`. A note whose path would clash with another note or
//! folder after sanitizing and case folding gets a short digest of its exact
//! source path appended, so every note path stays unique on any filesystem.

use std::collections::{BTreeMap, BTreeSet};

const FORBIDDEN: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*', '[', ']', '#'];

/// Longest sanitized label for one path component, in bytes.
const MAX_LABEL: usize = 60;

/// Most source directories mirrored as vault folders. The dashboard's vault
/// walk stops 16 folders deep (`crates/mct-cli/src/web/obsidian.rs`).
const MAX_MIRROR_DEPTH: usize = 12;

/// Hex digits of the source-path digest appended to a clashing note name.
const DIGEST_LEN: usize = 16;

fn component(value: &str) -> String {
    let mut cleaned: String = value
        .chars()
        .map(|ch| {
            if ch.is_control() || FORBIDDEN.contains(&ch) {
                '_'
            } else {
                ch
            }
        })
        .collect();
    cleaned = cleaned.trim_end_matches([' ', '.']).to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        cleaned = "_".to_string();
    }

    let device_name = cleaned
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches([' ', '.'])
        .to_ascii_uppercase();
    let reserved = matches!(device_name.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            device_name.strip_prefix(prefix).is_some_and(|suffix| {
                suffix.len() == 1 && matches!(suffix.as_bytes()[0], b'1'..=b'9')
            })
        });
    if reserved {
        cleaned.insert(0, '_');
    }
    cleaned
}

/// A bounded ASCII label for one source path component. ASCII avoids
/// Unicode normalization clashes; dropping leading dots keeps the folder
/// visible in Obsidian, which hides dot-folders.
fn label(part: &str) -> String {
    let ascii: String = component(part)
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                ch
            } else {
                '_'
            }
        })
        .take(MAX_LABEL)
        .collect();
    let trimmed = ascii.trim_start_matches('.').trim_end_matches([' ', '.']);
    if trimmed.is_empty() {
        "_".to_string()
    } else {
        component(trimmed)
    }
}

/// The note path for `source` under `folder`, mirroring its directories,
/// without the `.md` extension. Directories deeper than
/// [`MAX_MIRROR_DEPTH`] are joined into the last mirrored folder, which keeps
/// paths bounded and every note within the dashboard's vault walk.
fn mirrored_stem(folder: &str, source: &str) -> String {
    let parts: Vec<&str> = source.split('/').filter(|part| !part.is_empty()).collect();
    let (name, directories) = parts.split_last().unwrap_or((&"", &[]));
    let mut labels: Vec<String> = directories.iter().map(|part| label(part)).collect();
    if labels.len() > MAX_MIRROR_DEPTH {
        let deepest = directories[MAX_MIRROR_DEPTH - 1..].join("_");
        labels.truncate(MAX_MIRROR_DEPTH - 1);
        labels.push(label(&deepest));
    }
    labels.push(label(name));

    let mut stem = folder.to_string();
    for label in labels {
        stem.push('/');
        stem.push_str(&label);
    }
    stem
}

/// `true` for a stem that a paginated map page of another note could produce
/// (`add_map_pages` writes `<stem>-page-<n>.md`).
fn looks_like_map_page(stem: &str) -> bool {
    stem.rsplit_once("-page-")
        .is_some_and(|(_, page)| !page.is_empty() && page.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Maps each source path to a unique note path under `folder` that mirrors
/// the source tree. Clashing names, compared case-insensitively against every
/// other note and every folder, get a digest of the exact source path.
fn mirrored_note_paths(folder: &str, sources: BTreeSet<&str>) -> BTreeMap<String, String> {
    let stems: Vec<(&str, String)> = sources
        .into_iter()
        .map(|source| (source, mirrored_stem(folder, source)))
        .collect();

    let mut uses: BTreeMap<String, usize> = BTreeMap::new();
    let mut folders = BTreeSet::new();
    for (_, stem) in &stems {
        *uses.entry(format!("{stem}.md").to_lowercase()).or_default() += 1;
        let mut prefix = stem.as_str();
        while let Some((parent, _)) = prefix.rsplit_once('/') {
            folders.insert(parent.to_lowercase());
            prefix = parent;
        }
    }

    stems
        .into_iter()
        .map(|(source, stem)| {
            let key = format!("{stem}.md").to_lowercase();
            let clashes = uses.get(&key).is_some_and(|count| *count > 1)
                || folders.contains(&key)
                || looks_like_map_page(&stem);
            let note = if clashes {
                let digest = crate::hash_note(source);
                format!("{stem}_{}.md", &digest[..DIGEST_LEN])
            } else {
                format!("{stem}.md")
            };
            (source.to_string(), note)
        })
        .collect()
}

/// Maps source paths to safe note paths under `files/` that mirror the
/// source tree. Sorting before collision resolution makes the result stable
/// across filesystems.
pub(crate) fn file_note_paths<'a>(
    paths: impl IntoIterator<Item = &'a str>,
) -> BTreeMap<String, String> {
    mirrored_note_paths("files", paths.into_iter().collect())
}

/// Maps every non-root source directory to a safe note path under
/// `directories/` that mirrors the source tree.
pub(crate) fn directory_note_paths<'a>(
    paths: impl IntoIterator<Item = &'a str>,
) -> BTreeMap<String, String> {
    let mut directories = BTreeSet::new();
    for path in paths {
        let mut prefix = String::new();
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        for part in parts.iter().take(parts.len().saturating_sub(1)) {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(part);
            directories.insert(prefix.clone());
        }
    }

    mirrored_note_paths(
        "directories",
        directories.iter().map(String::as_str).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_notes_mirror_the_source_tree() {
        let notes = file_note_paths(["src/lib.rs", "src/parse/mod.rs", "README.md"]);
        assert_eq!(notes["src/lib.rs"], "files/src/lib.rs.md");
        assert_eq!(notes["src/parse/mod.rs"], "files/src/parse/mod.rs.md");
        assert_eq!(notes["README.md"], "files/README.md.md");
    }

    #[test]
    fn directory_notes_mirror_the_source_tree() {
        let notes = directory_note_paths(["src/parse/mod.rs", "src/lib.rs", "a.rs"]);
        assert_eq!(
            notes,
            BTreeMap::from([
                ("src".to_string(), "directories/src.md".to_string()),
                (
                    "src/parse".to_string(),
                    "directories/src/parse.md".to_string()
                ),
            ])
        );
    }

    #[test]
    fn deep_directories_are_joined_into_the_last_mirrored_folder() {
        let deep = (1..=15).map(|n| format!("d{n}")).collect::<Vec<_>>();
        let source = format!("{}/x.rs", deep.join("/"));
        let notes = file_note_paths([source.as_str()]);
        assert_eq!(
            notes[&source],
            "files/d1/d2/d3/d4/d5/d6/d7/d8/d9/d10/d11/d12_d13_d14_d15/x.rs.md"
        );
        assert_eq!(
            notes[&source].matches('/').count(),
            MAX_MIRROR_DEPTH + 1,
            "files/ plus the mirrored folders"
        );
    }

    #[test]
    fn dot_folders_stay_visible_in_obsidian() {
        let notes = file_note_paths([".github/workflows/ci.yml"]);
        assert_eq!(
            notes[".github/workflows/ci.yml"],
            "files/github/workflows/ci.yml.md"
        );
    }

    #[test]
    fn case_only_and_sanitized_clashes_get_a_digest() {
        let notes = file_note_paths(["a/X.rs", "a/x.rs", "b/a<b.rs", "b/a_b.rs", "c.rs"]);
        for source in ["a/X.rs", "a/x.rs", "b/a<b.rs", "b/a_b.rs"] {
            let digest = &crate::hash_note(source)[..DIGEST_LEN];
            assert!(
                notes[source].ends_with(&format!("_{digest}.md")),
                "{notes:?}"
            );
        }
        assert_eq!(notes["c.rs"], "files/c.rs.md");
    }

    #[test]
    fn a_note_never_shares_its_name_with_a_folder() {
        // `x` would become `files/x.md`, the folder that holds `x.md/y.rs`.
        let notes = file_note_paths(["x", "x.md/y.rs"]);
        assert_ne!(notes["x"], "files/x.md");
        assert_eq!(notes["x.md/y.rs"], "files/x.md/y.rs.md");
    }

    #[test]
    fn names_that_look_like_map_pages_get_a_digest() {
        let notes = directory_note_paths(["src/a-page-2/x.rs", "src/a/y.rs"]);
        assert!(notes["src/a-page-2"].starts_with("directories/src/a-page-2_"));
        assert_eq!(notes["src/a"], "directories/src/a.md");
    }

    #[test]
    fn unsafe_reserved_unicode_and_case_only_paths_are_safe_and_stable() {
        let paths = [
            "CON.rs",
            "con.rs",
            "AUX.txt",
            "com1",
            "LPT9",
            "a. ",
            "a<>:\\|?*[x]#.rs",
            "../../x.rs",
            "/absolute",
            "A/a.rs",
            "a/A.rs",
            "a.md/child.rs",
            "a/child.rs",
            "é.rs",
            "é.rs",
            "COM¹.txt",
            ".hidden.rs",
        ];
        let notes = file_note_paths(paths);
        let mut seen = BTreeSet::new();
        for note in notes.values() {
            let relative = note.strip_prefix("files/").unwrap_or_default();
            assert!(!relative.is_empty(), "{note}");
            for part in relative.split('/') {
                assert!(part.is_ascii() && part.len() < 100, "{note}");
                assert!(!part.starts_with('.'), "{note}");
                assert!(!part.chars().any(|ch| FORBIDDEN.contains(&ch)), "{note}");
                assert!(part != ".." && !part.is_empty(), "{note}");
            }
            assert!(seen.insert(note.to_lowercase()), "{note}");
        }
        assert_eq!(component("NUL.txt"), "_NUL.txt");
        assert_eq!(component("COM9"), "_COM9");
        assert_eq!(component("bad. "), "bad");
        assert_eq!(label("CON.rs"), "_CON.rs");
        let long = "長".repeat(400);
        assert!(file_note_paths([long.as_str()])[&long].len() < 100);
        assert_eq!(notes, file_note_paths(paths.into_iter().rev()));
    }
}
