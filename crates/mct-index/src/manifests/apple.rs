//! Swift and Objective-C dependency declarations: Swift Package Manager,
//! CocoaPods and Carthage.

use super::script::{tokens, Kind};
use super::ManifestDependency;

/// The `.package(…)` dependencies of a `Package.swift`, each named by its
/// package identity: the last component of its `url` or `path`, without
/// `.git`, or its registry `id`. The requirement reads as SwiftPM spells
/// it: `from 1.2.0`, `exact 1.2.0`, `upToNextMinor 1.2.0`, `branch main`,
/// `revision 5e1f…`, or a range `1.0.0..<2.0.0`. A manifest is Swift code,
/// so a package built from a variable is not found.
pub(super) fn parse_package_swift(contents: &str) -> Vec<ManifestDependency> {
    let mut deps = Vec::new();
    let mut after_call = 0;
    for token in tokens(contents, false) {
        if token.start < after_call || token.text != "." || !matches!(token.kind, Kind::Code) {
            continue;
        }
        let Some(args) = contents[token.start..]
            .strip_prefix(".package")
            .and_then(|tail| tail.trim_start().strip_prefix('('))
        else {
            continue;
        };
        let Some((args, close)) = balanced(args) else {
            break;
        };
        after_call = contents.len() - close.len();
        let location = arguments(args).find_map(|arg| {
            ["url", "path", "id"]
                .iter()
                .find_map(|key| labeled_string(arg, key))
        });
        let Some(location) = location.filter(|location| !location.contains("\\(")) else {
            continue;
        };
        let identity = location
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default();
        let name = identity.strip_suffix(".git").unwrap_or(identity);
        if !name.is_empty() {
            deps.push(ManifestDependency {
                name: name.to_string(),
                version: arguments(args).find_map(requirement),
            });
        }
    }
    deps
}

/// Split a call into arguments at top-level commas.
fn arguments(mut args: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        args = args.trim_start();
        if args.is_empty() {
            return None;
        }
        let mut depth = 0usize;
        for token in tokens(args, false) {
            if !matches!(token.kind, Kind::Code) {
                continue;
            }
            match token.text {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                "," if depth == 0 => {
                    let (arg, rest) = args.split_at(token.start);
                    args = &rest[1..];
                    return Some(arg.trim_end());
                }
                _ => {}
            }
        }
        Some(std::mem::take(&mut args).trim_end())
    })
}

fn balanced(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    for token in tokens(text, false) {
        if !matches!(token.kind, Kind::Code) {
            continue;
        }
        match token.text {
            "(" => depth += 1,
            ")" if depth == 0 => return Some(text.split_at(token.start)),
            ")" => depth -= 1,
            _ => {}
        }
    }
    None
}

fn labeled_string<'arg>(arg: &'arg str, label: &str) -> Option<&'arg str> {
    let value = arg.strip_prefix(label)?.trim_start().strip_prefix(':')?;
    let (body, rest) = quoted(value.trim_start())?;
    rest.trim().is_empty().then_some(body)
}

fn requirement(arg: &str) -> Option<String> {
    for label in ["exact", "from", "branch", "revision"] {
        if let Some(value) = labeled_string(arg, label) {
            return Some(format!("{label} {value}"));
        }
    }
    for label in ["upToNextMinor", "upToNextMajor"] {
        if let Some(inner) = arg
            .strip_prefix('.')
            .and_then(|arg| arg.strip_prefix(label))
        {
            let from = inner.trim_start().strip_prefix('(')?.strip_suffix(')')?;
            let value = labeled_string(from.trim(), "from")?;
            return Some(format!("{label} {value}"));
        }
    }
    let (lower, tail) = quoted(arg)?;
    let tail = tail.trim_start();
    for operator in ["..<", "..."] {
        if let Some(upper) = tail.strip_prefix(operator) {
            let (upper, rest) = quoted(upper.trim_start())?;
            return rest
                .trim()
                .is_empty()
                .then(|| format!("{lower}{operator}{upper}"));
        }
    }
    None
}

/// The `pod 'Name', 'requirement', …` lines of a `Podfile`. Requirements
/// are joined (`>= 1.0, < 2.0`); a pod from `:git`, `:path` or `:podspec`
/// has none. A subspec (`Firebase/Analytics`) keeps its full name.
pub(super) fn parse_podfile(contents: &str) -> Vec<ManifestDependency> {
    contents
        .lines()
        .filter_map(|line| {
            let line = without_hash_comment(line).trim();
            let args = line.strip_prefix("pod")?;
            if !args.starts_with('(') && !args.starts_with(char::is_whitespace) {
                return None;
            }
            let args = args.trim_start();
            let args = match args.strip_prefix('(') {
                Some(args) => balanced(args)?.0,
                None => args,
            };
            let mut args = arguments(args);
            let (name, rest) = quoted(args.next()?)?;
            if !rest.is_empty() || name.contains("#{") || name.is_empty() {
                return None;
            }
            let requirements: Vec<_> = args
                .map_while(|arg| {
                    let (value, rest) = quoted(arg)?;
                    rest.is_empty().then_some(value)
                })
                .collect();
            Some(ManifestDependency {
                name: name.to_string(),
                version: (!requirements.is_empty()).then(|| requirements.join(", ")),
            })
        })
        .collect()
}

/// The `github`, `git` and `binary` lines of a `Cartfile` (or
/// `Cartfile.private`): `github "owner/repo" ~> 1.0`, named `owner/repo`;
/// a `git` or `binary` one is named by the last component of its URL
/// without `.git` or `.json`. The rest of the line is the requirement
/// (`~> 1.0`, `== 2.0`, or a branch or tag in quotes).
pub(super) fn parse_cartfile(contents: &str) -> Vec<ManifestDependency> {
    contents
        .lines()
        .filter_map(|line| {
            let line = without_hash_comment(line).trim();
            let (kind, rest) = line.split_once(char::is_whitespace)?;
            if !["github", "git", "binary"].contains(&kind) {
                return None;
            }
            let rest = rest.trim_start();
            let (location, requirement) = quoted(rest)?;
            let name = if kind == "github" {
                location
            } else {
                let last = location.trim_end_matches('/').rsplit('/').next()?;
                last.strip_suffix(".git")
                    .or_else(|| last.strip_suffix(".json"))
                    .unwrap_or(last)
            };
            let requirement = requirement.trim();
            let version = if requirement.starts_with(['"', '\'']) {
                let (version, rest) = quoted(requirement)?;
                if !rest.trim().is_empty() {
                    return None;
                }
                version
            } else {
                requirement
            };
            Some(ManifestDependency {
                name: name.to_string(),
                version: (!version.is_empty()).then(|| version.to_string()),
            })
        })
        .collect()
}

fn without_hash_comment(line: &str) -> &str {
    tokens(line, true)
        .find(|token| matches!(token.kind, Kind::Code) && token.text == "#")
        .map_or(line, |token| &line[..token.start])
}

/// A leading quoted string and the remaining input.
fn quoted(text: &str) -> Option<(&str, &str)> {
    let token = tokens(text, false).next()?;
    match token.kind {
        Kind::Quoted(body) => Some((body, &text[token.text.len()..])),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(deps: Vec<ManifestDependency>) -> Vec<(String, Option<String>)> {
        deps.into_iter().map(|d| (d.name, d.version)).collect()
    }

    #[test]
    fn swift_packages_are_named_by_identity_with_their_requirement() {
        let manifest = r#"// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Demo",
    dependencies: [
        .package(url: "https://github.com/apple/swift-argument-parser.git", from: "1.3.0"),
        .package(url: "https://github.com/vapor/vapor", exact: "4.99.3"),
        .package(url: "https://github.com/pointfreeco/swift-snapshot-testing.git", .upToNextMinor(from: "1.16.0")),
        .package(url: "https://github.com/apple/swift-nio.git", "2.0.0"..<"3.0.0"),
        .package(url: "https://github.com/demo/edge.git", branch: "main"),
        .package(path: "../LocalKit"),
        .package(id: "mona.LinkedList", from: "1.0.0"),
    ],
    targets: [.target(name: "Demo", dependencies: [.product(name: "Vapor", package: "vapor")])]
)
"#;
        assert_eq!(
            pairs(parse_package_swift(manifest)),
            [
                ("swift-argument-parser".into(), Some("from 1.3.0".into())),
                ("vapor".into(), Some("exact 4.99.3".into())),
                (
                    "swift-snapshot-testing".into(),
                    Some("upToNextMinor 1.16.0".into())
                ),
                ("swift-nio".into(), Some("2.0.0..<3.0.0".into())),
                ("edge".into(), Some("branch main".into())),
                ("LocalKit".into(), None),
                ("mona.LinkedList".into(), Some("from 1.0.0".into())),
            ]
        );
    }

    #[test]
    fn podfile_pods_keep_their_requirements() {
        let podfile = "platform :ios, '15.0'\ntarget 'App' do\n  pod 'Alamofire', '~> 5.9'\n  pod 'Firebase/Analytics'\n  pod 'SnapKit', '>= 5.0, < 6.0'\n  pod 'Local', :path => '../Local'\n  # pod 'Old', '1.0'\nend\n";
        assert_eq!(
            pairs(parse_podfile(podfile)),
            [
                ("Alamofire".into(), Some("~> 5.9".into())),
                ("Firebase/Analytics".into(), None),
                ("SnapKit".into(), Some(">= 5.0, < 6.0".into())),
                ("Local".into(), None),
            ]
        );
    }

    #[test]
    fn cartfile_entries_are_named_by_repository() {
        let cartfile = "github \"Alamofire/Alamofire\" ~> 5.9\ngit \"https://example.com/demo/Kit.git\" \"develop\"\nbinary \"https://example.com/Sdk.json\" == 2.1\n# github \"old/Old\"\n";
        assert_eq!(
            pairs(parse_cartfile(cartfile)),
            [
                ("Alamofire/Alamofire".into(), Some("~> 5.9".into())),
                ("Kit".into(), Some("develop".into())),
                ("Sdk".into(), Some("== 2.1".into())),
            ]
        );
    }
    #[test]
    fn swift_ignores_commented_and_quoted_calls_and_reads_spaced_ranges() {
        let manifest = r##"
        // .package(url: "https://example.com/line.git", from: "1.0.0")
        /* outer /* nested */ .package(url: "https://example.com/block.git", from: "1.0.0") */
        let example = #".package(url: "https://example.com/string.git", from: "1.0.0")"#
        let dependencies: [Package.Dependency] = [
            .package (url: "https://example.com/real.git", "1.0.0" ..< "2.0.0"),
        ]
        "##;
        assert_eq!(
            pairs(parse_package_swift(manifest)),
            [("real".into(), Some("1.0.0..<2.0.0".into()))]
        );
    }

    #[test]
    fn cartfile_preserves_hashes_inside_quotes() {
        let cartfile = r#"github "acme/Kit" "release#2" # pinned branch"#;
        assert_eq!(
            pairs(parse_cartfile(cartfile)),
            [("acme/Kit".into(), Some("release#2".into()))]
        );
    }
}
