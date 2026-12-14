//! Keyword search across every indexed surface, and the module/file dependency graph.

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::time::Instant;

use mct_index::QueryScope;
use serde_json::{json, Value};

use super::{contains_ci, csv, text, uint, Params};
use crate::web::Site;

const GROUP_LIMIT_ALL: usize = 8;
const GROUP_LIMIT_SCOPE: usize = 100;
/// With no query the search lists everything, so the groups are wider.
const GROUP_LIMIT_ALL_EMPTY: usize = 50;
const GROUP_LIMIT_SCOPE_EMPTY: usize = 2000;
/// Safety cap for the graph; `all=1` lifts it.
const MAX_NODES: usize = 5000;
const MAX_EXTERNAL: usize = 200;

fn symbol_id(site: &Site, path: &str, name: &str, line: u32) -> Option<usize> {
    site.symbols.get(path)?.iter().copied().find(|id| {
        let symbol = &site.navigation.symbols[*id];
        symbol.name == name && symbol.line == line
    })
}

fn group(total: usize, items: Vec<Value>, limit: usize) -> Value {
    json!({ "total": total, "items": items.into_iter().take(limit).collect::<Vec<_>>() })
}

pub(super) fn search(site: &Site, params: &Params) -> Value {
    let started = Instant::now();
    let query = text(params, "q");
    let scope = match text(params, "scope") {
        "" => "all",
        other => other,
    };
    let languages = csv(params, "language");
    let kinds = csv(params, "kind");
    let browsing = query.is_empty();
    let limit = match (scope == "all", browsing) {
        (true, false) => GROUP_LIMIT_ALL,
        (true, true) => GROUP_LIMIT_ALL_EMPTY,
        (false, false) => GROUP_LIMIT_SCOPE,
        (false, true) => GROUP_LIMIT_SCOPE_EMPTY,
    };
    let wants = |name: &str| scope == "all" || scope == name;
    let language_ok = |language: &str| languages.is_empty() || languages.contains(&language);
    let mut groups = serde_json::Map::new();

    if wants("symbols") {
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        let mut total = 0;
        let hits = if browsing {
            Vec::new()
        } else {
            site.index
                .search_symbols(query, QueryScope::default())
                .unwrap_or_default()
        };
        let exact = site
            .navigation
            .symbols
            .iter()
            .filter(|s| contains_ci(&s.name, query));
        let candidates = hits
            .iter()
            .map(|h| {
                (
                    h.name.as_str(),
                    h.kind.as_str(),
                    h.language.as_str(),
                    h.relative_path.as_str(),
                    h.line,
                    h.parent.as_deref(),
                )
            })
            .chain(exact.map(|s| {
                (
                    s.name.as_str(),
                    s.kind.as_str(),
                    s.language.as_str(),
                    s.relative_path.as_str(),
                    s.line,
                    s.parent.as_deref(),
                )
            }));
        for (name, kind, language, path, line, parent) in candidates {
            if !language_ok(language) || !(kinds.is_empty() || kinds.contains(&kind)) {
                continue;
            }
            if !seen.insert((path, name, line)) {
                continue;
            }
            total += 1;
            // Only the page shown is rendered; the rest is just counted.
            if items.len() >= limit {
                continue;
            }
            let id = symbol_id(site, path, name, line);
            let refs = site.references.get(name).copied().unwrap_or(0);
            items.push(json!({ "type": "symbol", "title": name, "kind": kind, "language": language, "path": path,
                "line": line, "snippet": parent.map_or_else(|| kind.to_string(), |p| format!("{kind} en {p}")),
                "symbolId": id, "refs": refs }));
        }
        groups.insert("symbols".into(), group(total, items, limit));
    }
    if wants("files") || wants("dependencies") {
        let items: Vec<Value> = site
            .navigation
            .files
            .iter()
            .filter(|file| language_ok(&file.language) && contains_ci(&file.relative_path, query))
            .map(|file| {
                let path = file.relative_path.as_str();
                json!({ "type": "file", "title": path.rsplit('/').next().unwrap_or(path), "path": path, "language": file.language,
                    "snippet": path, "symbols": site.symbols.get(path).map_or(0, Vec::len),
                    "imports": site.imports.get(path).map_or(0, Vec::len),
                    "importedBy": site.importers.get(path).map_or(0, Vec::len) })
            })
            .collect();
        if wants("files") {
            groups.insert("files".into(), group(items.len(), items.clone(), limit));
        }
        if wants("dependencies") {
            let linked: Vec<Value> = items
                .into_iter()
                .filter(|item| {
                    item["imports"].as_u64().unwrap_or(0) + item["importedBy"].as_u64().unwrap_or(0)
                        > 0
                })
                .map(|mut item| {
                    item["type"] = json!("dependency");
                    item
                })
                .collect();
            groups.insert("dependencies".into(), group(linked.len(), linked, limit));
        }
    }
    // Literal search needs something to look for, so it stays out of the empty listing.
    if wants("code") && !browsing {
        let scope = QueryScope::default();
        let hits = site.index.search_literals(query, scope).unwrap_or_default();
        let items: Vec<Value> = hits
            .iter()
            .filter(|hit| language_ok(&hit.language))
            .map(|hit| json!({ "type": "code", "title": hit.symbol.as_ref().map_or(hit.relative_path.as_str(), |(name, _)| name.as_str()),
                "path": hit.relative_path, "line": hit.line, "language": hit.language, "snippet": hit.text,
                "note": "literal" }))
            .collect();
        groups.insert("code".into(), group(items.len(), items, limit));
    }
    for (name, kind) in [("duplicates", "duplicate"), ("deadCode", "dead-code")] {
        if !wants(name) {
            continue;
        }
        // Asked per type so one type's findings never use up the other's page.
        let listed = super::findings::list(
            site,
            &Params::from([
                ("size".into(), "200".into()),
                ("q".into(), query.into()),
                ("type".into(), kind.into()),
            ]),
        );
        let items: Vec<Value> = listed["items"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter(|row| language_ok(row["language"].as_str().unwrap_or("")))
            .map(|row| json!({ "type": kind, "title": row["title"], "path": row["path"], "line": row["line"],
                "language": row["language"], "key": row["key"], "state": row["state"],
                "snippet": row["path"] }))
            .collect();
        let total = if languages.is_empty() {
            listed["total"].as_u64().map_or(items.len(), |n| n as usize)
        } else {
            items.len()
        };
        groups.insert(name.into(), group(total, items, limit));
    }
    if wants("obsidian") {
        let query_lower = query.to_lowercase();
        let items: Vec<Value> = site
            .vault
            .notes
            .iter()
            .filter_map(|note| {
                let in_meta = contains_ci(&note.title, query)
                    || contains_ci(&note.path, query)
                    || note.tags.iter().any(|tag| contains_ci(tag, query));
                let body_hit = (!in_meta)
                    .then(|| note.body_line(&query_lower))
                    .flatten()
                    .map(str::to_string);
                (in_meta || body_hit.is_some()).then(|| {
                    json!({ "type": "note", "title": note.title, "path": note.path,
                    "snippet": body_hit.unwrap_or_else(|| note.path.clone()), "tags": note.tags })
                })
            })
            .collect();
        groups.insert("obsidian".into(), group(items.len(), items, limit));
    }
    json!({ "query": query, "mode": "keyword", "semantic": false, "tookMs": started.elapsed().as_millis(), "groups": groups })
}

/// Directory-level module of a file: its first `depth` directory segments.
fn module_of(path: &str, depth: usize) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    let take = depth.min(parts.len().saturating_sub(1));
    if take == 0 {
        "(root)".to_string()
    } else {
        parts[..take].join("/")
    }
}

pub(super) fn dependencies(site: &Site, params: &Params) -> Value {
    let level = if text(params, "level") == "file" {
        "file"
    } else {
        "dir"
    };
    let depth = uint(params, "group", 2).clamp(1, 6);
    let hops = uint(params, "depth", 2).clamp(1, 6);
    let focus = text(params, "focus");
    let max_nodes = if text(params, "all") == "1" {
        usize::MAX
    } else {
        uint(params, "limit", MAX_NODES).max(1)
    };
    let node_of = |path: &str| {
        if level == "file" {
            path.to_string()
        } else {
            module_of(path, depth)
        }
    };
    let languages = csv(params, "language");
    let file_language: BTreeMap<&str, &str> = site
        .navigation
        .files
        .iter()
        .map(|file| (file.relative_path.as_str(), file.language.as_str()))
        .collect();
    let mut weights: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut members: BTreeMap<String, usize> = BTreeMap::new();
    let mut node_language: BTreeMap<String, &str> = BTreeMap::new();
    for (path, language) in &file_language {
        let node = node_of(path);
        *members.entry(node.clone()).or_default() += 1;
        node_language.entry(node).or_insert(language);
    }
    let mut file_edges = Vec::new();
    for (from, targets) in &site.imports {
        for to in targets {
            file_edges.push((from.clone(), to.clone()));
            let (a, b) = (node_of(from), node_of(to));
            if a != b {
                *weights.entry((a, b)).or_default() += 1;
            }
        }
    }
    let cycles = mct_index::find_cycles(&file_edges);
    let in_cycle: BTreeSet<String> = cycles.iter().flatten().map(|path| node_of(path)).collect();
    let mut out_degree: BTreeMap<&str, usize> = BTreeMap::new();
    let mut in_degree: BTreeMap<&str, usize> = BTreeMap::new();
    for ((from, to), weight) in &weights {
        *out_degree.entry(from).or_default() += weight;
        *in_degree.entry(to).or_default() += weight;
    }
    let focus_node = (!focus.is_empty()).then(|| node_of(focus));
    let selected: BTreeSet<String> = match &focus_node {
        Some(start) if members.contains_key(start) => {
            let mut seen = BTreeSet::from([start.clone()]);
            let mut queue = VecDeque::from([(start.clone(), 0)]);
            while let Some((node, distance)) = queue.pop_front() {
                if distance == hops {
                    continue;
                }
                for (from, to) in weights.keys() {
                    let next = if *from == node {
                        to
                    } else if *to == node {
                        from
                    } else {
                        continue;
                    };
                    if seen.len() < max_nodes && seen.insert(next.clone()) {
                        queue.push_back((next.clone(), distance + 1));
                    }
                }
            }
            seen
        }
        _ => {
            // Nodes in a cycle come first, so cutting the graph never hides the
            // cycles the page announces; the rest follow by how connected they are.
            let mut ranked: Vec<&String> = members.keys().collect();
            ranked.sort_by_key(|node| {
                (
                    !in_cycle.contains(node.as_str()),
                    std::cmp::Reverse(
                        out_degree.get(node.as_str()).unwrap_or(&0)
                            + in_degree.get(node.as_str()).unwrap_or(&0),
                    ),
                )
            });
            ranked.into_iter().take(max_nodes).cloned().collect()
        }
    };
    let nodes: Vec<Value> = selected
        .iter()
        .filter(|node| languages.is_empty() || languages.contains(node_language.get(node.as_str()).unwrap_or(&"")))
        .map(|node| {
            let imports = out_degree.get(node.as_str()).copied().unwrap_or(0);
            let importers = in_degree.get(node.as_str()).copied().unwrap_or(0);
            json!({ "id": node, "label": node.rsplit('/').next().unwrap_or(node), "kind": level,
                "language": node_language.get(node.as_str()), "files": members.get(node), "imports": imports,
                "importers": importers, "cycle": in_cycle.contains(node), "unused": importers == 0 })
        })
        .collect();
    let shown: BTreeSet<&str> = nodes
        .iter()
        .filter_map(|node| node["id"].as_str())
        .collect();
    let edges: Vec<Value> = weights
        .iter()
        .filter(|((from, to), _)| shown.contains(from.as_str()) && shown.contains(to.as_str()))
        .map(|((from, to), weight)| json!({ "from": from, "to": to, "weight": weight }))
        .collect();
    // A full `status()` costs ~40 ms and the snapshot is fixed: compute it once.
    let external: &[Value] = match site.external_dependencies.get() {
        Some(cached) => cached,
        None => match site.index.status() {
            Ok(status) => site.external_dependencies.get_or_init(|| {
                status
                    .dependencies
                    .into_iter()
                    .map(|manifest| {
                        let dependencies: Vec<Value> = manifest
                            .dependencies
                            .iter()
                            .take(MAX_EXTERNAL)
                            .map(|dep| json!({ "name": dep.name, "version": dep.version }))
                            .collect();
                        json!({ "manifest": manifest.manifest_path, "language": manifest.language,
                                "count": manifest.dependencies.len(), "dependencies": dependencies })
                    })
                    .collect()
            }),
            // Empty for this answer only: the next request retries.
            Err(_) => &[],
        },
    };
    json!({
        "level": level, "group": depth, "focus": focus_node, "hops": hops,
        "totalNodes": members.len(), "totalEdges": weights.len(),
        "truncated": members.len() > max_nodes,
        "nodes": nodes, "edges": edges,
        "cycles": cycles.iter().take(50).collect::<Vec<_>>(),
        "external": external,
        "edgeKinds": ["imports"],
    })
}
