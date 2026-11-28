//! `mct-cli clean`: report and reclaim the storage of `.mct-index/` (roadmap
//! item 35). The logic lives in `mct_index::clean`; this module only decides
//! what to print. The output is plain text for people, not TOON or JSON.

use std::path::Path;

use mct_index::clean::{self, Action, Report, Request};

pub fn run(root: &Path, request: Request, apply: bool) -> anyhow::Result<()> {
    let report = clean::clean(root, request, apply)?;
    print!("{}", render(root, &report));
    Ok(())
}

fn render(root: &Path, report: &Report) -> String {
    if report.entries.is_empty() {
        return format!("No .mct-index in {}: nothing to clean.\n", root.display());
    }
    let heading = if report.applied {
        "cleaned"
    } else {
        "dry run, nothing changed"
    };
    let mut out = format!("{} ({heading})\n", root.join(".mct-index").display());
    for entry in &report.entries {
        out.push_str(&format!(
            "  {:<26} {:>10}  {}\n",
            entry.name,
            human(entry.bytes),
            label(entry.action, report.applied)
        ));
    }
    if report.applied {
        out.push_str(&format!(
            "Size {} -> {} (freed {})\n",
            human(report.bytes_before),
            human(report.bytes_after),
            human(report.bytes_before.saturating_sub(report.bytes_after))
        ));
    } else {
        out.push_str(&format!(
            "Size {}. Run again with --yes to apply.\n",
            human(report.bytes_before)
        ));
    }
    out
}

fn label(action: Action, applied: bool) -> String {
    match action {
        Action::Keep(reason) => format!("keep: {reason}"),
        Action::Compact if applied => "compacted".into(),
        Action::Compact => "would compact".into(),
        Action::Remove if applied => "removed".into(),
        Action::Remove => "would remove".into(),
    }
}

fn human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use mct_index::clean::Entry;

    fn entry(name: &str, bytes: u64, action: Action) -> Entry {
        Entry {
            name: name.into(),
            bytes,
            action,
        }
    }

    #[test]
    fn human_sizes_pick_a_readable_unit() {
        assert_eq!(human(0), "0 B");
        assert_eq!(human(1023), "1023 B");
        assert_eq!(human(1024), "1.0 KB");
        assert_eq!(human(5 * 1024 * 1024 + 512 * 1024), "5.5 MB");
    }

    #[test]
    fn a_dry_run_says_what_would_happen_and_how_to_apply() {
        let report = Report {
            entries: vec![
                entry("index.sqlite3", 2048, Action::Compact),
                entry(
                    "obsidian",
                    1024,
                    Action::Keep("Obsidian vault, --obsidian deletes it"),
                ),
            ],
            applied: false,
            bytes_before: 3072,
            bytes_after: 3072,
        };

        let text = render(Path::new("/project"), &report);

        assert!(text.contains("dry run, nothing changed"));
        assert!(text.contains("would compact"));
        assert!(text.contains("keep: Obsidian vault, --obsidian deletes it"));
        assert!(text.contains("Run again with --yes to apply."));
    }

    #[test]
    fn an_applied_cleanup_reports_the_size_it_freed() {
        let report = Report {
            entries: vec![entry("index.sqlite3", 1024, Action::Compact)],
            applied: true,
            bytes_before: 2048,
            bytes_after: 1024,
        };

        let text = render(Path::new("/project"), &report);

        assert!(text.contains("compacted"));
        assert!(text.contains("Size 2.0 KB -> 1.0 KB (freed 1.0 KB)"));
    }

    #[test]
    fn a_folder_that_is_absent_says_so() {
        let report = Report {
            entries: Vec::new(),
            applied: false,
            bytes_before: 0,
            bytes_after: 0,
        };

        let text = render(Path::new("/project"), &report);

        assert_eq!(text, "No .mct-index in /project: nothing to clean.\n");
    }
}
