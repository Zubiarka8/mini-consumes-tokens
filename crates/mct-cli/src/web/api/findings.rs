//! Findings: duplicate groups and dead-code candidates with their review state.
//!
//! One list endpoint serves the Duplicates, Dead code and Reviews pages; they
//! differ only in the `type` filter, so filtering and paging exist once.

use serde_json::{json, Value};

use mct_index::reviews::{HistoryEvent, Resolution};

use super::{code, contains_ci, csv, facet, page_bounds, text, Params};
use crate::web::Site;

const MEMBER_PREVIEW: usize = 6;
const UNREVIEWED: &str = "unreviewed";

/// Review times are milliseconds; the API, like the rest of it, uses Unix
/// seconds. A time of 0 means the source recorded none (`A1`).
fn known_time(at: u64) -> Option<u64> {
    (at > 0).then_some(at / 1000)
}

fn event_json(event: &HistoryEvent) -> Value {
    json!({
        "from": event.from.value(),
        "to": event.to.value(),
        "at": known_time(event.at),
        "note": event.note,
        "source": event.format.value(),
    })
}

/// `state` is what the page shows: a stored state, `needs-reevaluation` or
/// `resolved-but-detected`; `previousState` is the stored one behind it.
fn review_fields(site: &Site, key: &str) -> Value {
    let resolution = site.reviews.resolution(key);
    let winner = resolution.and_then(|resolution| resolution.winner.as_ref());
    // A held decision takes no effect, so the page lists it as actionable
    // (the default filters hide `dismissed` and `false-positive`).
    let held = resolution.is_some_and(|resolution| resolution.held);
    json!({
        "key": key,
        "number": site.numbers.get(key),
        "state": resolution.map_or(UNREVIEWED, Resolution::effective_label),
        "previousState": resolution.map_or(UNREVIEWED, |resolution| resolution.state().value()),
        "note": winner.map_or("", |winner| winner.note.as_str()),
        "updated": winner.and_then(|winner| known_time(winner.at)),
        "source": winner.map(|winner| winner.format.value()),
        "revision": site.reviews.revision(key),
        "readOnly": site.reviews.read_only_reason().is_some(),
        // The decision would hide the finding, but an unreadable review file
        // may hold a later one, so it is shown without taking effect.
        "held": held,
    })
}

fn history_json(site: &Site, key: &str) -> Value {
    site.reviews.history(key).iter().map(event_json).collect()
}

pub(in crate::web) fn review_json(site: &Site, key: &str) -> Value {
    let mut value = review_fields(site, key);
    value["history"] = history_json(site, key);
    value
}

/// The duplicate group a review key names: the group's own key or one of
/// its members' (ADR-049).
pub(in crate::web) fn group_of_key(site: &Site, key: &str) -> Option<usize> {
    site.review_keys
        .iter()
        .position(|candidate| candidate == key)
        .or_else(|| {
            site.member_keys
                .iter()
                .position(|members| members.iter().any(|member| member == key))
        })
}

pub(in crate::web) fn review_sources_current(site: &Site, key: &str) -> bool {
    if let Some(id) = group_of_key(site, key) {
        return site.duplicates.groups[id]
            .members
            .iter()
            .all(|member| code::read_lines(site, &member.path, 1, 1).is_some());
    }
    site.dead
        .iter()
        .find(|candidate| candidate.key == key)
        .is_some_and(|candidate| {
            let symbol = &site.navigation.symbols[candidate.symbol];
            code::read_lines(site, &symbol.relative_path, 1, 1).is_some()
        })
}

fn top_directory(path: &str) -> &str {
    path.split_once('/').map_or("", |(directory, _)| directory)
}

/// Bounded display summary shared by finding rows and recent activity, never an identity.
pub(super) fn duplicate_title(group: &mct_index::DuplicateGroup) -> String {
    let mut title = group
        .members
        .iter()
        .take(MEMBER_PREVIEW)
        .map(|m| m.symbol_name.as_str())
        .collect::<Vec<_>>()
        .join(" ≈ ");
    let omitted = group.members.len().saturating_sub(MEMBER_PREVIEW);
    if omitted > 0 {
        title.push_str(&format!(" (+{omitted})"));
    }
    title
}

pub(super) fn duplicate_row(site: &Site, id: usize) -> Value {
    let group = &site.duplicates.groups[id];
    let key = &site.review_keys[id];
    let first = &group.members[0];
    // DuplicateGroup guarantees path order, so adjacent changes count files
    // without allocating a set on every list/detail request.
    let file_count = 1 + group
        .members
        .windows(2)
        .filter(|pair| pair[0].path != pair[1].path)
        .count();
    let directory = top_directory(&first.path);
    let scope = if file_count == 1 {
        "same-file"
    } else if group
        .members
        .iter()
        .all(|member| top_directory(&member.path) == directory)
    {
        "cross-file"
    } else {
        "cross-module"
    };
    let members: Vec<Value> = group
        .members
        .iter()
        .take(MEMBER_PREVIEW)
        .map(|m| json!({ "path": m.path, "start": m.start_line, "end": m.end_line, "name": m.symbol_name, "kind": m.symbol_kind }))
        .collect();
    let mut row = review_fields(site, key);
    // The group shows its most pending member; a state filter matches a
    // group when any member has the state (ADR-049).
    let summary = site.reviews.summary(&site.member_keys[id]);
    row["state"] = json!(summary.label);
    row["reviewedMembers"] = json!(summary.reviewed);
    row["memberStates"] = site.member_keys[id]
        .iter()
        .map(|member| {
            site.reviews
                .resolution(member)
                .map_or(UNREVIEWED, Resolution::effective_label)
        })
        .collect();
    row["type"] = json!("duplicate");
    row["rank"] = json!(id);
    row["group"] = json!(id);
    let omitted = group.members.len().saturating_sub(MEMBER_PREVIEW);
    row["title"] = json!(duplicate_title(group));
    row["language"] = json!(group.language);
    row["path"] = json!(first.path);
    row["line"] = json!(first.start_line);
    row["kind"] = json!(first.symbol_kind);
    row["lines"] = json!(group.line_count);
    row["tokens"] = json!(group.token_count);
    row["verdict"] = json!(group
        .verdict
        .level
        .as_str()
        .to_lowercase()
        .replace('_', "-"));
    row["priority"] = json!(group.priority.level.as_str());
    row["scope"] = json!(scope);
    row["memberCount"] = json!(group.members.len());
    row["membersOmitted"] = json!(omitted);
    // Over the whole group: `members` below is only a preview, so a count taken from it is wrong.
    row["fileCount"] = json!(file_count);
    row["members"] = Value::Array(members);
    row
}

pub(super) fn dead_row(site: &Site, index: usize) -> Value {
    let candidate = &site.dead[index];
    let symbol = &site.navigation.symbols[candidate.symbol];
    let mut row = review_fields(site, &candidate.key);
    row["type"] = json!("dead-code");
    row["rank"] = json!(index);
    row["symbolId"] = json!(candidate.symbol);
    row["title"] = json!(symbol.name);
    row["language"] = json!(symbol.language);
    row["path"] = json!(symbol.relative_path);
    row["line"] = json!(symbol.line);
    row["endLine"] = json!(symbol.end_line);
    row["kind"] = json!(symbol.kind);
    row["parent"] = json!(symbol.parent);
    row["refs"] = json!(0);
    // The area comes from the project's own folders; visibility and confidence
    // from `dead_assessment`. The heuristic has no severity.
    row["area"] = json!(candidate.area);
    row["visibility"] = json!(candidate.assessment.visibility);
    row["confidence"] = json!(candidate.assessment.confidence);
    row["severity"] = Value::Null;
    // Only when the index has one, so a project without framework
    // conventions gets the row it always had.
    if !candidate.possible_entry_points.is_empty() {
        row["possibleEntryPoints"] = json!(candidate.possible_entry_points);
    }
    row
}

fn haystack(row: &Value) -> String {
    // `#12` finds the finding a person saw numbered 12.
    let mut text = format!(
        "#{} {} {}",
        row["number"],
        row["title"].as_str().unwrap_or(""),
        row["path"].as_str().unwrap_or("")
    );
    for member in row["members"].as_array().into_iter().flatten() {
        text.push(' ');
        text.push_str(member["name"].as_str().unwrap_or(""));
        text.push(' ');
        text.push_str(member["path"].as_str().unwrap_or(""));
    }
    text
}

fn sort_key(row: &Value, field: &str) -> (i64, String) {
    match &row[field] {
        Value::Number(number) => (number.as_i64().unwrap_or(0), String::new()),
        Value::String(text) => (0, text.to_lowercase()),
        _ => (0, String::new()),
    }
}

const FILTER_FIELDS: [&str; 8] = [
    "type",
    "state",
    "language",
    "kind",
    "verdict",
    "scope",
    "confidence",
    "area",
];

pub(super) fn list(site: &Site, params: &Params) -> Value {
    let wanted = text(params, "type");
    let mut rows: Vec<Value> = Vec::new();
    if wanted != "dead-code" {
        rows.extend((0..site.duplicates.groups.len()).map(|id| duplicate_row(site, id)));
    }
    if wanted != "duplicate" {
        rows.extend((0..site.dead.len()).map(|index| dead_row(site, index)));
    }
    let query = text(params, "q");
    let dir = text(params, "dir").trim_end_matches('/');
    rows.retain(|row| {
        let matches_path = |path: &str| {
            dir.is_empty()
                || path == dir
                || path
                    .strip_prefix(dir)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        if let Some(id) = row["group"].as_u64() {
            // The JSON members are only a preview. Filtering must use the full
            // group without changing its identity, count or pagination unit.
            let members = &site.duplicates.groups[id as usize].members;
            members.iter().any(|member| matches_path(&member.path))
                && (query.is_empty()
                    || contains_ci(&haystack(row), query)
                    || members.iter().any(|member| {
                        contains_ci(&member.symbol_name, query) || contains_ci(&member.path, query)
                    }))
        } else {
            matches_path(row["path"].as_str().unwrap_or("")) && contains_ci(&haystack(row), query)
        }
    });
    let facets: serde_json::Map<String, Value> = FILTER_FIELDS
        .iter()
        .map(|field| {
            (
                (*field).to_string(),
                facet(rows.iter().filter_map(|row| row[*field].as_str())),
            )
        })
        .collect();
    for field in FILTER_FIELDS {
        let allowed = csv(params, field);
        if !allowed.is_empty() {
            rows.retain(|row| {
                allowed.contains(&row[field].as_str().unwrap_or(""))
                    || (field == "state"
                        && row["memberStates"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(|state| allowed.contains(&state.as_str().unwrap_or(""))))
            });
        }
    }
    let sort = match text(params, "sort") {
        "" => "rank",
        other => other,
    };
    rows.sort_by(|a, b| {
        sort_key(a, sort)
            .cmp(&sort_key(b, sort))
            .then(sort_key(a, "rank").cmp(&sort_key(b, "rank")))
    });
    if text(params, "order") == "desc" {
        rows.reverse();
    }
    let (page, size, start) = page_bounds(params, rows.len(), 25);
    let total = rows.len();
    let items: Vec<Value> = rows.into_iter().skip(start).take(size).collect();
    json!({ "total": total, "page": page, "size": size, "items": items, "facets": facets })
}

/// Lines of distinct member code sent with one duplicate group; members past it fall back to `excerpt`.
const MEMBER_CODE_BUDGET: usize = 1500;

/// A finding is addressed by its review key, or by `type` and its readable `number`.
pub(super) fn detail(site: &Site, params: &Params) -> Result<Value, (u16, &'static str)> {
    let key = match text(params, "key") {
        "" => {
            let kind = mct_index::reviews::Kind::parse(text(params, "type"))
                .ok_or((400, "missing key or type"))?;
            let number = text(params, "number")
                .parse::<u64>()
                .map_err(|_| (400, "invalid number"))?;
            site.numbers
                .key(kind, number)
                .ok_or((404, "unknown finding"))?
        }
        key => key,
    };
    if let Some(id) = site
        .review_keys
        .iter()
        .position(|candidate| candidate == key)
    {
        let group = &site.duplicates.groups[id];
        let mut row = duplicate_row(site, id);
        let mut budget = MEMBER_CODE_BUDGET;
        // Members often share a file: read and hash each one once per request.
        let mut files: std::collections::HashMap<&str, Option<String>> = Default::default();
        let mut seen: std::collections::HashSet<Vec<String>> = std::collections::HashSet::new();
        row["members"] = group
            .members
            .iter()
            .zip(&site.member_keys[id])
            .map(|(m, member_key)| {
                // The full body, so an assistant can compare the copies; `excerpt` is only the start.
                // Identical bodies are printed once by the client, so only a new body spends budget.
                let text = files
                    .entry(m.path.as_str())
                    .or_insert_with(|| code::read_indexed_text(site, &m.path).ok());
                let body = text
                    .as_deref()
                    .map(|text| code::slice_lines(text, m.start_line as usize, m.end_line as usize))
                    .filter(|(lines, _)| seen.contains(lines) || lines.len() <= budget);
                if let Some((lines, _)) = &body {
                    if seen.insert(lines.clone()) {
                        budget -= lines.len();
                    }
                }
                json!({ "path": m.path, "start": m.start_line, "end": m.end_line, "name": m.symbol_name,
                        "kind": m.symbol_kind, "lines": m.line_count, "tokens": m.token_count, "excerpt": m.excerpt,
                        "code": body.as_ref().map(|(lines, _)| lines), "codeTruncated": body.as_ref().is_some_and(|(_, cut)| *cut),
                        "review": review_json(site, member_key) })
            })
            .collect();
        row["membersOmitted"] = json!(0);
        row["reasons"] = group
            .verdict
            .reasons
            .iter()
            .map(|reason| reason.as_str())
            .collect();
        row["priorityReason"] = json!(group.priority.reason);
        // What the detector itself found different, so the comparison marks
        // its lines instead of guessing with a text diff. Values and lines
        // follow the member order; only the first differences are listed.
        let evidence = &group.evidence;
        row["evidence"] = json!({
            "identifierPattern": evidence.identifier_pattern.as_str(),
            "distinct": evidence.distinct_differences,
            "differences": evidence.differences.iter().map(|difference| json!({
                "kind": difference.kind.as_str(),
                "values": difference.values,
                "lines": difference.lines,
            })).collect::<Vec<_>>(),
            "warnings": evidence.warnings.iter().map(|warning| warning.code.as_str()).collect::<Vec<_>>(),
        });
        row["method"] = json!({
            "kind": "token-sequence",
            "normalization": site.duplicates.options.normalization.as_str(),
        });
        let mut analysis = String::new();
        crate::duplicates::render_group(
            &mut analysis,
            id + 1,
            group,
            site.duplicates.options.normalization,
        );
        row["analysis"] = json!(analysis);
        row["history"] = history_json(site, key);
        return Ok(row);
    }
    let index = site
        .dead
        .iter()
        .position(|candidate| candidate.key == key)
        .ok_or((404, "unknown finding"))?;
    let mut row = dead_row(site, index);
    let symbol_id = site.dead[index].symbol;
    let mut params = Params::new();
    params.insert("id".into(), symbol_id.to_string());
    row["detail"] = code::symbol(site, &params)?;
    row["method"] = json!({ "kind": "no-indexed-reference-by-name" });
    row["history"] = history_json(site, key);
    Ok(row)
}
