use rusqlite_migration::{Migrations, M};

/// The clause of migration 13 (ADR-026). A macro so the migration and its
/// enumeration test (`schema/module_shadow_tests.rs`) share one literal.
macro_rules! shadowed_module_predicate {
    () => {
        "AND NOT (s.kind = 'module' AND r.kind <> 'imports' AND r.target_kind IS NULL
                       AND EXISTS (SELECT 1 FROM symbols o
                                   WHERE o.file_id = s.file_id AND o.name = s.name
                                     AND o.parent IS s.parent AND o.kind <> 'module'))"
    };
}

/// Versioned schema migrations, applied in order by [`crate::Index::open`].
/// Migration 33's `relation_candidates` view up to its file-scope rule; a
/// later migration that keeps the view and adds a rule repeats it.
macro_rules! candidates_view_33_head {
    () => {
        concat!(
            candidates_view_head_start!(),
            r#"s.id IN (SELECT symbol_id FROM ts_alias_candidates
                                     WHERE relation_id = r.id))"#,
            candidates_view_head_rest!(),
        )
    };
}

/// Migration 38's head: the alias check looks up the one candidate instead
/// of listing every alias target for each same-named symbol, which SQLite
/// re-ran per candidate (1.9 s for one `@/lib/source` import).
macro_rules! candidates_view_38_head {
    () => {
        candidates_view_38_head!("pt.file_id")
    };
    ($pt_file:literal) => {
        concat!(
            candidates_view_head_start!(),
            r#"EXISTS (SELECT 1 FROM ts_alias_candidates tac
                                     WHERE tac.relation_id = r.id AND tac.symbol_id = s.id))"#,
            candidates_view_head_rest!($pt_file),
        )
    };
    ($pt_file:literal, $statement:literal, $same_name:expr, $ancestors:expr) => {
        concat!(
            candidates_view_head_start!($statement, $same_name),
            r#"EXISTS (SELECT 1 FROM ts_alias_candidates tac
                                     WHERE tac.relation_id = r.id AND tac.symbol_id = s.id))"#,
            candidates_view_head_rest!($pt_file, $ancestors),
        )
    };
    ($pt_file:literal, $statement:literal, $same_name:expr, $ancestors:expr, $own_project:expr) => {
        concat!(
            candidates_view_head_start!($statement, $same_name),
            r#"EXISTS (SELECT 1 FROM ts_alias_candidates tac
                                     WHERE tac.relation_id = r.id AND tac.symbol_id = s.id))"#,
            candidates_view_head_rest!($pt_file, $ancestors, $own_project),
        )
    };
}

/// The names of a relation's qualifier's ancestors that may hold the
/// candidate's parent: the qualifier's inheritance chain (at most 8 deep),
/// minus the ones an own member of a nearer ancestor shadows. It depends only
/// on the qualifier, the language and the relation's name, not on the
/// candidate, but SQLite re-evaluates it for every candidate.
macro_rules! ancestor_names {
    () => {
        ancestor_names!("", "")
    };
    ($type_project:expr, $own_project:expr) => {
        concat!(
            r#"WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language"#,
            $type_project,
            r#"
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language"#,
            $own_project,
            r#"
                                             WHERE b.depth < a.depth)"#
        )
    };
}

/// The symbols a relation names directly: every one with its name.
macro_rules! same_name_symbols {
    () => {
        "SELECT id FROM symbols WHERE name = r.to_name"
    };
}

/// Whether the view accepts only symbols of the file at `r.target_path`: an
/// include directory or a web root can place the target in another file.
macro_rules! names_one_file {
    () => {
        "(r.target_path IS NOT NULL AND r.include_spec IS NULL AND r.web_app IS NULL)"
    };
}

/// [`same_name_symbols`] cut to the ones that can pass the qualifier test and,
/// without a qualifier, the local scope test, read from `temp.cs` (the scope's
/// names, indexed by name and parent, and by name and only file). Every
/// symbol it leaves out fails one of them later in the view, so the candidates
/// stay the same; the view's cost is one test per relation and same-named
/// symbol, which is tens of millions on a project with a common name.
///
/// A relation that pins its target's module reads that module's symbols
/// (`temp.cs_mod`): otherwise each package that names a common type tests the
/// homonyms of every other package. Only an inherited member, whose parent is
/// not the qualifier, may be declared in another module.
///
/// A relation that pins its target's file reads the symbols of that file only
/// ([`names_one_file`]), so links to one of many `README` notes do not test
/// all the others.
macro_rules! qualified_same_name_symbols {
    () => {
        concat!(
            "SELECT id FROM symbols WHERE name = r.to_name AND ",
            names_one_file!(),
            "
                      AND file_id = (SELECT id FROM files WHERE relative_path = r.target_path)
                    UNION ALL
                    SELECT id FROM temp.cs WHERE name = r.to_name AND r.qualifier IS NULL
                      AND r.target_module IS NULL AND only_file IS NULL AND NOT ",
            names_one_file!(),
            "
                    UNION ALL
                    SELECT id FROM temp.cs WHERE name = r.to_name AND r.qualifier IS NULL
                      AND r.target_module IS NULL AND only_file = caller.file_id AND NOT ",
            names_one_file!(),
            "
                    UNION ALL
                    SELECT id FROM temp.cs WHERE name = r.to_name AND parent = r.qualifier
                      AND r.target_module IS NULL AND NOT ",
            names_one_file!(),
            "
                    UNION ALL
                    SELECT id FROM temp.cs_mod WHERE name = r.to_name AND module = r.target_module
                      AND (r.qualifier IS NULL OR parent = r.qualifier) AND NOT ",
            names_one_file!(),
            "
                    UNION ALL
                    SELECT id FROM temp.cs WHERE name = r.to_name
                      AND parent >= r.qualifier || '<' AND parent < r.qualifier || '=' AND NOT ",
            names_one_file!(),
            "
                    UNION ALL
                    SELECT id FROM temp.cs WHERE name = r.to_name AND NOT ",
            names_one_file!(),
            "
                      AND parent IN (SELECT qa.name FROM temp.qa qa
                                     WHERE qa.q = r.qualifier AND qa.n = r.to_name
                                       AND qa.lang = COALESCE(r.target_language, cf.language)
                                       AND qa.project IS cf.project)"
        )
    };
}

/// [`ancestor_names`] read from `temp.qa`, which the refresh fills once per
/// distinct (qualifier, language, name) instead of once per candidate.
macro_rules! stored_ancestor_names {
    () => {
        "SELECT qa.name FROM temp.qa qa
                           WHERE qa.q = r.qualifier AND qa.lang = sf.language AND qa.n = r.to_name
                             AND qa.project IS cf.project"
    };
}

/// [`candidates_view_33_head`] up to its alias membership check.
macro_rules! candidates_view_head_start {
    () => {
        candidates_view_head_start!("CREATE VIEW relation_candidates AS", same_name_symbols!())
    };
    ($statement:literal, $same_name:expr) => {
        concat!(
            $statement,
            r#"
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    "#,
            $same_name,
            r#"
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name
                      AND (r.target_path IS NOT NULL
                           OR r.target_kind = 'module')
                    UNION ALL
                    SELECT symbol_id FROM ts_alias_candidates
                    WHERE relation_id = r.id AND (substr(r.module, 1, 2) = '@/' OR substr(r.module, 1, 1) = '#')
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND (((substr(r.module, 1, 2) = '@/' OR substr(r.module, 1, 1) = '#')
                        AND "#
        )
    };
}

/// [`candidates_view_33_head`] after its alias membership check.
/// `$pt_file` is the parent-type check's file column: only migration 39
/// passes `+pt.file_id`; the others keep `pt.file_id`.
macro_rules! candidates_view_head_rest {
    () => {
        candidates_view_head_rest!("pt.file_id")
    };
    ($pt_file:literal) => {
        candidates_view_head_rest!($pt_file, ancestor_names!())
    };
    ($pt_file:literal, $ancestors:expr) => {
        candidates_view_head_rest!($pt_file, $ancestors, "")
    };
    ($pt_file:literal, $ancestors:expr, $own_project:expr) => {
        concat!(
        r#"
                  OR (r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language"#,
        $own_project,
        r#")
                           AND s.parent IN (
                           "#,
        $ancestors,
        r#")))
                  AND (r.target_path IS NULL
                       OR (r.include_spec IS NOT NULL
                           AND NOT EXISTS (SELECT 1 FROM files beside WHERE beside.relative_path = r.target_path)
                           AND EXISTS (SELECT 1 FROM include_dirs d
                               WHERE (d.directory = '' OR substr(cf.relative_path, 1, length(d.directory) + 1) = d.directory || '/')
                                 AND sf.relative_path = CASE WHEN d.include_path = '' THEN '' ELSE d.include_path || '/' END || r.include_spec))
                       OR sf.relative_path = CASE
                           WHEN r.web_app IS NULL THEN r.target_path
                           ELSE COALESCE(
                               (SELECT CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || w.root || '/'
                                FROM (SELECT wr.root, 2 AS rank FROM web_roots wr
                                      WHERE wr.directory = r.web_app
                                      UNION ALL
                                      SELECT 'static', 1 FROM files cfg
                                      WHERE cfg.relative_path IN (
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.js',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.ts',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.mjs',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.cjs')) w
                                ORDER BY w.rank DESC LIMIT 1)
                               || substr(r.target_path, length(CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END) + 8),
                               r.target_path)
                       END)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE "#,
        $pt_file,
        r#" = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0
                       OR (cf.language = 'rust' AND EXISTS (
                           SELECT 1 FROM cargo_packages cp
                           WHERE cp.crate_name = r.module
                             AND (cp.directory = '' OR substr(sf.relative_path, 1, length(cp.directory) + 1) = cp.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cp.directory)
                                   AND (cp.directory = '' OR substr(nested.directory, 1, length(cp.directory) + 1) = cp.directory || '/')
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       ))
                       OR (cf.language = 'rust' AND EXISTS (
                           SELECT 1 FROM cargo_renames cr
                           WHERE cr.alias = r.module
                             AND (cr.directory = '' OR substr(cf.relative_path, 1, length(cr.directory) + 1) = cr.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cr.directory)
                                   AND (cr.directory = '' OR substr(nested.directory, 1, length(cr.directory) + 1) = cr.directory || '/')
                                   AND substr(cf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                             AND substr(sf.relative_path, 1, length(cr.target_directory) + 1) = cr.target_directory || '/'
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cr.target_directory)
                                   AND substr(nested.directory, 1, length(cr.target_directory) + 1) = cr.target_directory || '/'
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       ))
                       OR (r.package IS NOT NULL AND EXISTS (
                           SELECT 1 FROM package_manifests pm
                           WHERE pm.name = r.package
                             AND (pm.directory = '' OR substr(sf.relative_path, 1, length(pm.directory) + 1) = pm.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM package_manifests nested
                                 WHERE length(nested.directory) > length(pm.directory)
                                   AND (pm.directory = '' OR substr(nested.directory, 1, length(pm.directory) + 1) = pm.directory || '/')
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       )))
                  AND (r.package IS NULL
                       OR NOT EXISTS (SELECT 1 FROM package_manifests named WHERE named.name = r.package)
                       OR EXISTS (SELECT 1 FROM package_manifests pm
                           WHERE pm.name = r.package
                             AND (pm.directory = '' OR substr(sf.relative_path, 1, length(pm.directory) + 1) = pm.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM package_manifests nested
                                 WHERE length(nested.directory) > length(pm.directory)
                                   AND (pm.directory = '' OR substr(nested.directory, 1, length(pm.directory) + 1) = pm.directory || '/')
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')))
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.top_level = 0 OR s.kind NOT IN ('method', 'field'))
"#
        )
    };
}

/// The rest of migration 33's view, before `shadowed_module_predicate!()`.
macro_rules! candidates_view_33_tail {
    () => {
        candidates_view_33_tail!(
            r#"EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))"#,
            r#"EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))"#
        )
    };
    ($in_module:expr, $qualifier_in_module:expr) => {
        candidates_view_33_tail!(
            $in_module,
            $qualifier_in_module,
            r#"NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field'))"#,
            r#"NOT EXISTS (
                           SELECT 1 FROM symbols p
                           WHERE p.file_id = s.file_id
                             AND p.id <> s.id
                             AND p.kind IN ('function', 'method')
                             AND (p.line < s.line
                                  OR (p.line = s.line AND p.column < s.column))
                             AND (p.end_line > s.end_line
                                  OR (p.line = s.line AND p.end_line = s.line
                                      AND s.end_line = s.line
                                      AND p.column + p.byte_len >= s.column + s.byte_len)))"#
        )
    };
    ($in_module:expr, $qualifier_in_module:expr, $not_a_local:expr, $not_nested:expr) => {
        concat!(
        r#"                  AND (s.file_scoped = 0 OR sf.id = cf.id)
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR "#,
        $in_module,
        r#"
                       OR (s.parent IS NOT r.qualifier
                           AND "#,
        $qualifier_in_module,
        r#"))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND NOT (r.kind IN ('extends', 'implements')
                           AND sf.language IN ('csharp', 'cpp')
                           AND s.kind IN ('method', 'function', 'field', 'variable', 'constant'))
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR "#,
        $not_a_local,
        r#")
                  AND (sf.id = cf.id
                       OR s.kind <> 'function'
                       OR s.end_line IS NULL
                       OR "#,
        $not_nested,
        r#")))
                  "#
        )
    };
}

/// Migration 35's rule: a production file's relation that names its target
/// by name alone offers no candidate in a fixture.
macro_rules! fixture_role_predicate {
    () => {
        r#"                  AND (cf.role <> 'production'
                       OR sf.role <> 'fixture'
                       OR r.target_path IS NOT NULL
                       OR r.module IS NOT NULL
                       OR r.qualifier IS NOT NULL
                       OR r.package IS NOT NULL
                       OR r.target_module IS NOT NULL)
"#
    };
}

/// Migration 37's rule: a function's local or parameter (a `variable`
/// whose parent names a function or method of its file) is a candidate
/// only for a relation written inside that function, in its own file.
macro_rules! local_scope_predicate {
    () => {
        r#"                  AND (s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field'))
                       OR (sf.id = cf.id
                           AND EXISTS (SELECT 1 FROM symbols p
                                       WHERE p.file_id = s.file_id AND p.name = s.parent
                                         AND p.kind IN ('function', 'method')
                                         AND r.line >= p.line
                                         AND r.line <= COALESCE(p.end_line, p.line))))
"#
    };
}

/// ` AND` the file aliased `$file` can share a project with the relation's
/// file `cf`: a file outside every project is visible from all of them.
macro_rules! same_project {
    ($file:literal) => {
        concat!(
            " AND (cf.project IS NULL OR ",
            $file,
            ".project IS NULL OR ",
            $file,
            ".project = cf.project)"
        )
    };
}

/// Migration 45's rule: a name reaches no symbol of another project of the
/// same language. A relation that pins its target's file is exact already.
macro_rules! project_scope_predicate {
    () => {
        r#"                  AND (r.target_path IS NOT NULL
                       OR cf.project IS NULL
                       OR sf.project IS NULL
                       OR sf.project = cf.project)
"#
    };
}

/// The body of the `ts_alias_candidates` view: the module each `@/` or `#`
/// import reaches through a path alias. `$sf_language` and `$s_kind` are the
/// target's language and kind columns and `$only` an extra ` AND` on the
/// relation. The view takes them plain. The refresh passes the columns with a
/// `+`, which keeps SQLite from starting at every JS/TS file or module, so it
/// looks up the few paths an alias can mean.
macro_rules! ts_alias_select {
    ($sf_language:literal, $s_kind:literal, $only:literal) => {
        concat!(
            r#"                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id AND cf.language = 'javascript_typescript'
                JOIN ts_configs config ON (config.directory = '' OR substr(cf.relative_path, 1, length(config.directory) + 1) = config.directory || '/')
                JOIN ts_paths mapping ON mapping.manifest_path = config.manifest_path
                JOIN files sf ON "#,
            $sf_language,
            r#" = 'javascript_typescript'
                JOIN symbols s ON s.file_id = sf.id AND "#,
            $s_kind,
            r#" = 'module'
                WHERE r.targets_parsed = 1"#,
            $only,
            r#" AND r.external = 0 AND r.kind = 'imports'
                  AND r.target_kind = 'module' AND substr(r.module, 1, 2) = '@/'
                  AND NOT EXISTS (SELECT 1 FROM ts_configs nearer
                      WHERE length(nearer.directory) > length(config.directory)
                        AND (config.directory = '' OR substr(nearer.directory, 1, length(config.directory) + 1) = config.directory || '/')
                        AND substr(cf.relative_path, 1, length(nearer.directory) + 1) = nearer.directory || '/')
                  AND substr(r.module, 1, instr(mapping.pattern, '*') - 1) = substr(mapping.pattern, 1, instr(mapping.pattern, '*') - 1)
                  AND substr(r.module, length(r.module) - length(mapping.pattern) + instr(mapping.pattern, '*') + 1) = substr(mapping.pattern, instr(mapping.pattern, '*') + 1)
                  AND length(r.module) >= length(mapping.pattern) - 1
                  AND sf.relative_path IN (
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)),
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.ts',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.tsx',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.js',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.jsx',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '/index.ts',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '/index.js'
                  )
                UNION ALL
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id AND cf.language = 'javascript_typescript'
                JOIN package_manifests package ON (package.directory = '' OR substr(cf.relative_path, 1, length(package.directory) + 1) = package.directory || '/')
                JOIN package_imports mapping ON mapping.manifest_path = package.manifest_path
                JOIN files sf ON "#,
            $sf_language,
            r#" = 'javascript_typescript'
                JOIN symbols s ON s.file_id = sf.id AND "#,
            $s_kind,
            r#" = 'module'
                WHERE r.targets_parsed = 1"#,
            $only,
            r#" AND r.external = 0 AND r.kind = 'imports'
                  AND r.target_kind = 'module' AND substr(r.module, 1, 1) = '#'
                  AND NOT EXISTS (SELECT 1 FROM package_manifests nearer
                      WHERE length(nearer.directory) > length(package.directory)
                        AND (package.directory = '' OR substr(nearer.directory, 1, length(package.directory) + 1) = package.directory || '/')
                        AND substr(cf.relative_path, 1, length(nearer.directory) + 1) = nearer.directory || '/')
                  AND ((instr(mapping.pattern, '*') = 0 AND r.module = mapping.pattern)
                       OR (instr(mapping.pattern, '*') > 0
                           AND substr(r.module, 1, instr(mapping.pattern, '*') - 1) = substr(mapping.pattern, 1, instr(mapping.pattern, '*') - 1)
                           AND substr(r.module, length(r.module) - length(mapping.pattern) + instr(mapping.pattern, '*') + 1) = substr(mapping.pattern, instr(mapping.pattern, '*') + 1)
                           AND length(r.module) >= length(mapping.pattern)))
                  AND sf.relative_path IN (
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END),
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '.ts',
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '.tsx',
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '.js',
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '.jsx',
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '/index.ts',
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '/index.js'
                  )
                UNION ALL
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id AND cf.language = 'javascript_typescript'
                JOIN vite_aliases mapping ON (mapping.directory = '' OR substr(cf.relative_path, 1, length(mapping.directory) + 1) = mapping.directory || '/')
                JOIN files sf ON "#,
            $sf_language,
            r#" = 'javascript_typescript'
                JOIN symbols s ON s.file_id = sf.id AND "#,
            $s_kind,
            r#" = 'module'
                WHERE r.targets_parsed = 1"#,
            $only,
            r#" AND r.external = 0 AND r.kind = 'imports'
                  AND r.target_kind = 'module' AND substr(r.module, 1, 2) = '@/'
                  AND NOT EXISTS (SELECT 1 FROM vite_aliases nearer
                      WHERE length(nearer.directory) > length(mapping.directory)
                        AND (mapping.directory = '' OR substr(nearer.directory, 1, length(mapping.directory) + 1) = mapping.directory || '/')
                        AND substr(cf.relative_path, 1, length(nearer.directory) + 1) = nearer.directory || '/')
                  AND NOT EXISTS (SELECT 1 FROM ts_configs config
                      JOIN ts_paths same ON same.manifest_path = config.manifest_path AND same.pattern = mapping.pattern
                      WHERE (config.directory = '' OR substr(cf.relative_path, 1, length(config.directory) + 1) = config.directory || '/')
                        AND NOT EXISTS (SELECT 1 FROM ts_configs nearer
                            WHERE length(nearer.directory) > length(config.directory)
                              AND (config.directory = '' OR substr(nearer.directory, 1, length(config.directory) + 1) = config.directory || '/')
                              AND substr(cf.relative_path, 1, length(nearer.directory) + 1) = nearer.directory || '/'))
                  AND substr(r.module, 1, instr(mapping.pattern, '*') - 1) = substr(mapping.pattern, 1, instr(mapping.pattern, '*') - 1)
                  AND length(r.module) >= length(mapping.pattern)
                  AND sf.relative_path IN (
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'))),
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'))) || '.ts',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'))) || '.tsx',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'))) || '.js',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'))) || '.jsx',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'))) || '/index.ts',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'))) || '/index.js'
                  )"#
        )
    };
}

/// One schema for every language: symbols/relations carry a `language`
/// column rather than living in per-language tables, so adding a language
/// plugin never requires a migration.
pub fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(
            r#"
            CREATE TABLE files (
                id              INTEGER PRIMARY KEY,
                relative_path   TEXT NOT NULL UNIQUE,
                language        TEXT NOT NULL,
                content_hash    TEXT NOT NULL,
                last_indexed_at INTEGER NOT NULL
            );
            CREATE INDEX idx_files_language ON files(language);

            CREATE TABLE symbols (
                id       INTEGER PRIMARY KEY,
                file_id  INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
                name     TEXT NOT NULL,
                kind     TEXT NOT NULL,
                parent   TEXT,
                line     INTEGER NOT NULL,
                column   INTEGER NOT NULL,
                byte_len INTEGER NOT NULL
            );
            CREATE INDEX idx_symbols_name ON symbols(name);
            CREATE INDEX idx_symbols_file ON symbols(file_id);

            CREATE TABLE relations (
                id             INTEGER PRIMARY KEY,
                from_symbol_id INTEGER NOT NULL REFERENCES symbols(id) ON DELETE CASCADE,
                kind           TEXT NOT NULL,
                to_name        TEXT NOT NULL,
                to_symbol_id   INTEGER REFERENCES symbols(id) ON DELETE SET NULL,
                line           INTEGER NOT NULL,
                column         INTEGER NOT NULL,
                byte_len       INTEGER NOT NULL
            );
            CREATE INDEX idx_relations_from ON relations(from_symbol_id);
            CREATE INDEX idx_relations_to_name ON relations(to_name);
            CREATE INDEX idx_relations_kind ON relations(kind);

            CREATE VIRTUAL TABLE symbols_fts USING fts5(
                name,
                content = 'symbols',
                content_rowid = 'id'
            );
            CREATE TRIGGER symbols_ai AFTER INSERT ON symbols BEGIN
                INSERT INTO symbols_fts(rowid, name) VALUES (new.id, new.name);
            END;
            CREATE TRIGGER symbols_ad AFTER DELETE ON symbols BEGIN
                INSERT INTO symbols_fts(symbols_fts, rowid, name) VALUES ('delete', old.id, old.name);
            END;
            CREATE TRIGGER symbols_au AFTER UPDATE ON symbols BEGIN
                INSERT INTO symbols_fts(symbols_fts, rowid, name) VALUES ('delete', old.id, old.name);
                INSERT INTO symbols_fts(rowid, name) VALUES (new.id, new.name);
            END;

            -- Files skipped during indexing: either no LanguageParser is
            -- registered for the extension, or the file failed to parse. These
            -- are distinct causes surfaced separately by get_indexing_status.
            CREATE TABLE index_issues (
                id            INTEGER PRIMARY KEY,
                relative_path TEXT NOT NULL,
                issue_kind    TEXT NOT NULL,
                detail        TEXT NOT NULL,
                detected_at   INTEGER NOT NULL,
                UNIQUE(relative_path, issue_kind)
            );

            CREATE TABLE index_meta (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            "#,
        ),
        // Added when mct-lang-bash/mct-lang-powershell landed, alongside a
        // manifest scanner (see mct-index/src/manifests.rs) that is
        // deliberately NOT a LanguageParser — Cargo.toml/package.json/
        // requirements.txt/go.mod aren't source code to symbol-index, just
        // metadata about what a repo depends on. A separate migration, not
        // folded into the one above, so an existing `.mct-index/index.sqlite3`
        // gets this table added instead of needing a fresh index.
        M::up(
            r#"
            CREATE TABLE dependencies (
                id            INTEGER PRIMARY KEY,
                manifest_path TEXT NOT NULL,
                language      TEXT NOT NULL,
                name          TEXT NOT NULL,
                version       TEXT,
                UNIQUE(manifest_path, name)
            );
            CREATE INDEX idx_dependencies_manifest ON dependencies(manifest_path);
            CREATE INDEX idx_dependencies_name ON dependencies(name);
            "#,
        ),
        // Added for `list_symbols`: the 1-based end line of a symbol's node
        // (e.g. the closing brace of a function/class body), when the
        // `LanguageParser` that produced it populates `Location::end_line`.
        // Nullable, and added via ALTER TABLE rather than folded into the
        // schema above, so an existing `.mct-index/index.sqlite3` just
        // gets the column added (as NULL for every already-indexed row)
        // instead of needing a fresh index — those rows read back as `None`
        // until the next reindex repopulates them from a parser that sets it.
        M::up("ALTER TABLE symbols ADD COLUMN end_line INTEGER;"),
        // `to_symbol_id` was a best-effort FK, resolved by an unscoped
        // `SELECT id FROM symbols WHERE name = ?1 LIMIT 1` on every relation
        // written during reindex — non-deterministic on a duplicate name
        // (whichever row SQLite happened to return first) and never
        // backfilled retroactively. Nothing ever read it: every relation
        // query (`find_references`/`find_calls`/`find_callers`/
        // `impact_analysis`) resolves purely on the `to_name` string column,
        // narrowed by the `path`/`language` scope filters added in Fase 2
        // instead. See investigacion.md §B2 and issue #35.
        M::up("ALTER TABLE relations DROP COLUMN to_symbol_id;"),
        // Writer-declared depth of a symbol, where the language has one (a
        // Markdown ATX heading's `#`..`######`) — see `SymbolRecord::level`
        // in `mct-core`. Nullable and additive like `end_line` above: an
        // existing index gets the column added as NULL for every
        // already-indexed row, repopulated by the parser that sets it on
        // the next reindex. Every `LanguageParser` besides `mct-lang-md`
        // leaves it NULL.
        M::up("ALTER TABLE symbols ADD COLUMN level INTEGER;"),
        // `search_symbols` (issue #58): each symbol's name split into
        // lowercase words at camelCase/PascalCase/snake_case/kebab-case/
        // acronym boundaries (`HTTPServer` → `http server httpserver`), in a
        // standalone FTS5 table keyed by `symbols.id`. The words come from
        // `mct_split_words`, a Rust scalar function (`search.rs`) registered
        // on the connection before migrations run — SQL alone can't split
        // camelCase. That also means only this project's own software can
        // write `symbols` from here on, which CLAUDE.md already requires.
        // Backfilled here so an existing index is searchable without a
        // forced reindex; `symbols_fts` above is left untouched, so
        // `find_symbol`'s prefix mode is unchanged.
        M::up(
            r#"
            CREATE VIRTUAL TABLE symbol_words_fts USING fts5(words);
            INSERT INTO symbol_words_fts(rowid, words)
                SELECT id, mct_split_words(name) FROM symbols;
            CREATE TRIGGER symbol_words_ai AFTER INSERT ON symbols BEGIN
                INSERT INTO symbol_words_fts(rowid, words) VALUES (new.id, mct_split_words(new.name));
            END;
            CREATE TRIGGER symbol_words_ad AFTER DELETE ON symbols BEGIN
                DELETE FROM symbol_words_fts WHERE rowid = old.id;
            END;
            CREATE TRIGGER symbol_words_au AFTER UPDATE OF name ON symbols BEGIN
                UPDATE symbol_words_fts SET words = mct_split_words(new.name) WHERE rowid = old.id;
            END;
            "#,
        ),
        // `hybrid_search` (issue #61): one L2-normalised embedding vector
        // per symbol, as little-endian f32s, tagged with the model that
        // produced it (vectors from different models are not comparable).
        // Not backfilled — vectors come from an embedding model outside
        // SQLite, filled lazily by `semantic::refresh_embeddings`. Dropped
        // with the symbol via the FK cascade (`foreign_keys` is ON on every
        // connection), and on an in-place rename by the trigger, so a stale
        // vector never outlives the name it was computed from.
        M::up(
            r#"
            CREATE TABLE symbol_embeddings (
                symbol_id INTEGER PRIMARY KEY REFERENCES symbols(id) ON DELETE CASCADE,
                model     TEXT NOT NULL,
                vector    BLOB NOT NULL
            );
            CREATE INDEX idx_symbol_embeddings_model ON symbol_embeddings(model);
            CREATE TRIGGER symbol_embeddings_au AFTER UPDATE OF name, kind, parent ON symbols BEGIN
                DELETE FROM symbol_embeddings WHERE symbol_id = old.id;
            END;
            "#,
        ),
        // Prose string literals (`ParsedFile::literals`), so a quoted
        // `hybrid_search` finds an error/log message's file and line.
        // `symbol_id` is the innermost symbol enclosing the literal, resolved
        // at write time. `literals_fts` is an external-content table (the
        // text is stored once, in `literals`), kept in sync by the triggers,
        // which also fire for the `files` FK cascade. `detail=full` keeps
        // token positions, which phrase queries need; `remove_diacritics`
        // makes `café` match `cafe`. No embeddings for literals.
        //
        // Emptying every `content_hash` makes the next reindex re-parse every
        // file: the incremental skip compares git blob hashes, so an
        // unchanged file would otherwise never get its literals until a
        // `reindex --force`.
        M::up(
            r#"
            CREATE TABLE literals (
                id        INTEGER PRIMARY KEY,
                file_id   INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
                symbol_id INTEGER REFERENCES symbols(id) ON DELETE SET NULL,
                line      INTEGER NOT NULL,
                text      TEXT NOT NULL
            );
            CREATE INDEX idx_literals_file ON literals(file_id);
            CREATE INDEX idx_literals_symbol ON literals(symbol_id);

            CREATE VIRTUAL TABLE literals_fts USING fts5(
                text,
                content = 'literals',
                content_rowid = 'id',
                detail = full,
                tokenize = 'unicode61 remove_diacritics 1'
            );
            CREATE TRIGGER literals_ai AFTER INSERT ON literals BEGIN
                INSERT INTO literals_fts(rowid, text) VALUES (new.id, new.text);
            END;
            CREATE TRIGGER literals_ad AFTER DELETE ON literals BEGIN
                INSERT INTO literals_fts(literals_fts, rowid, text) VALUES ('delete', old.id, old.text);
            END;
            CREATE TRIGGER literals_au AFTER UPDATE OF text ON literals BEGIN
                INSERT INTO literals_fts(literals_fts, rowid, text) VALUES ('delete', old.id, old.text);
                INSERT INTO literals_fts(rowid, text) VALUES (new.id, new.text);
            END;

            UPDATE files SET content_hash = '';
            "#,
        ),
        // Qualified relation resolution (issue #97). The parser's evidence
        // about a relation's target (`mct_core::RelationTarget`) is stored
        // on the row; which symbols it may denote is *derived* by the
        // `relation_candidates` view, never stored, so a candidate can't
        // outlive a reindex of the file that declared it and nothing is ever
        // backfilled by name (the dropped `to_symbol_id` above was exactly
        // that). A candidate shares the relation's name and the language
        // the evidence names (the source file's own by default), and
        // satisfies every qualifier/path/module constraint; a call never
        // targets a whole-file module and a receiver (`member`) call only a
        // method. One candidate = resolved (unless `member`: the receiver's
        // type is unproven, so ambiguous), several = ambiguous, none =
        // unresolved, unless the parser proved `external`.
        //
        // `targets_parsed` is 0 on every pre-existing row: those were written
        // without evidence, so they read as unresolved until reparsed, which
        // emptying every `content_hash` forces on the next reindex.
        M::up(
            r#"
            ALTER TABLE relations ADD COLUMN qualifier TEXT;
            ALTER TABLE relations ADD COLUMN target_path TEXT;
            ALTER TABLE relations ADD COLUMN target_language TEXT;
            ALTER TABLE relations ADD COLUMN external INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE relations ADD COLUMN targets_parsed INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE relations ADD COLUMN module TEXT;
            ALTER TABLE relations ADD COLUMN member INTEGER NOT NULL DEFAULT 0;

            CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.name = r.to_name
                JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<')
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND NOT (r.kind = 'calls' AND s.kind = 'module');

            UPDATE files SET content_hash = '';
            "#,
        ),
        // Markdown notes as graph nodes (issue #98). Two further constraints
        // a parser may put on a relation's target: its `kind` (a note link
        // names the note's `module`, not a same-named heading) and a
        // `module` its file must declare (`[[beta#Shared]]` reaches `Shared`
        // only in the file whose note symbol is `beta`). Both are NULL on
        // existing rows, which keeps their candidates unchanged. The view is
        // recreated with the extra predicates; every file is reparsed so
        // notes get their module symbol and path-aware targets.
        M::up(
            r#"
            ALTER TABLE relations ADD COLUMN target_kind TEXT;
            ALTER TABLE relations ADD COLUMN target_module TEXT;

            DROP VIEW relation_candidates;
            CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.name = r.to_name
                JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<')
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND m.name = r.target_module))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module');

            UPDATE files SET content_hash = '';
            "#,
        ),
        // Parser-declared aliases (issue #135). Start empty: legacy relation
        // names cannot prove alias declarations. Reparse once after migration.
        //
        // The view keeps migration 10's single-SELECT shape and only widens
        // the target lookup: a `module` relation without an explicit path
        // also matches symbols declaring `to_name` as an alias, and a
        // `target_module` scope also matches a note by alias. Every other
        // predicate is unchanged, so an ambiguous scope still yields its
        // same-named sections, never the notes.
        //
        // Query-plan notes (measured with `relation_scale`): the lookup is a
        // correlated `IN` (UNION ALL: `IN` already deduplicates), because a
        // compound view is materialized under the `COUNT(*) ... WHERE
        // relation_id = r.id` lookups and an `OR` join was ~30x slower. The
        // `r.to_name IN (s.name, aliases of s)` term is implied by the lookup
        // but lets a `symbol_id = ?` query reach `relations` through
        // `idx_relations_to_name` instead of scanning every relation, and
        // `CROSS JOIN` keeps `sf` after `s`, so a `relation_id = ?` query
        // never walks `idx_files_language` per relation.
        M::up(
            r#"
            CREATE TABLE symbol_aliases (
                symbol_id INTEGER NOT NULL REFERENCES symbols(id) ON DELETE CASCADE,
                alias TEXT NOT NULL,
                PRIMARY KEY (symbol_id, alias)
            );
            CREATE INDEX idx_symbol_aliases_alias ON symbol_aliases(alias);

            DROP VIEW relation_candidates;
            CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<')
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module');

            UPDATE files SET content_hash = '';
            "#,
        ),
        // LuaRocks detail (issue #267): everything a rockspec declares, kept
        // apart from `dependencies`, which stays the one-row-per-name summary
        // every ecosystem shares (and which CLI and web read). One row per
        // entry in declaration order: repeated names, scopes, constraints,
        // platform tables and module maps all survive, and each section
        // records whether it was read completely. Purely additive: an
        // existing index gets the table empty and fills it on the next
        // reindex, which re-reads every manifest.
        M::up(
            r#"
            CREATE TABLE rockspec_items (
                id                 INTEGER PRIMARY KEY,
                manifest_path      TEXT NOT NULL,
                position           INTEGER NOT NULL,
                kind               TEXT NOT NULL,
                section            TEXT,
                scope              TEXT,
                platform           TEXT,
                namespace          TEXT,
                name               TEXT NOT NULL,
                version_constraint TEXT,
                path               TEXT,
                native             INTEGER NOT NULL DEFAULT 0,
                source             TEXT,
                state              TEXT NOT NULL,
                detail             TEXT,
                UNIQUE(manifest_path, position)
            );
            CREATE INDEX idx_rockspec_items_name ON rockspec_items(name);
            "#,
        ),
        // A file's `module` symbol shares its stem with the type declared in
        // it (PHP, Java, C#, TS), so a reference that no syntax pins to a
        // kind listed both and read as `ambiguous among 2` (issue #272, ADR-026).
        // The module is dropped from such a relation only when the same file
        // declares a same-named, same-parent symbol that is not a module:
        // that symbol satisfies every predicate the module did, so the
        // relation keeps a candidate. Every file is reparsed, as in the
        // earlier view changes.
        M::up(concat!(
            r#"
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<')
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  "#,
            shadowed_module_predicate!(),
            r#";

            UPDATE files SET content_hash = '';
            "#,
        )),
        // Possible framework entry points (issue #273, ADR-027). A parser may
        // declare that a framework could load a symbol by convention although
        // no source line names it; the rows belong to the symbol, so a
        // reparse or deletion of the declaring file replaces or removes them
        // through the cascade. The optional requirement (a manifest and the
        // package it must declare) is applied when a hint is read, against
        // `dependencies`, so a change to the manifest alone changes what is
        // shown. Every file is reparsed to declare its hints.
        M::up(
            r#"
            CREATE TABLE symbol_entry_points (
                symbol_id          INTEGER NOT NULL REFERENCES symbols(id) ON DELETE CASCADE,
                framework          TEXT NOT NULL,
                rule               TEXT NOT NULL,
                evidence           TEXT NOT NULL,
                requires_manifest  TEXT,
                requires_package   TEXT,
                requires_min_major INTEGER,
                PRIMARY KEY (symbol_id, framework, rule)
            );

            UPDATE files SET content_hash = '';
            "#,
        ),
        // A variable declared inside a function is reachable only from that
        // function's file (issue #320 D4, ADR-035): a Lua `speed()` in
        // `hud.lua` never resolves to a `local speed` of `physics.lua`. The
        // parent must be proven a function or method of the same file — a
        // same-named container there (a class, module, struct…) keeps the
        // variable a candidate from anywhere; a variable, constant or field
        // can't contain one. File-level variables and a global first
        // assigned in a function (no parent) are unaffected. No reparse: the
        // view reads only columns every index already has.
        M::up(concat!(
            r#"
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<')
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  "#,
            shadowed_module_predicate!(),
            r#";
            "#,
        )),
        // Declaration details (issue #321, ADR-034): a parser may record what
        // the syntax proves about a declaration — its header as written,
        // parameters, return type, visibility, modifiers and generics. Sparse:
        // a symbol without a row has no known details, and a NULL column is
        // "unknown". The rows belong to the symbol, so a reparse or deletion
        // of its file replaces or removes them through the cascade. Every
        // file is reparsed so parsers that emit details can record them.
        M::up(
            r#"
            CREATE TABLE symbol_details (
                symbol_id        INTEGER PRIMARY KEY REFERENCES symbols(id) ON DELETE CASCADE,
                signature        TEXT,
                return_type      TEXT,
                return_source    TEXT,
                visibility       TEXT,
                modifiers        TEXT,
                generics         TEXT,
                parameters_known INTEGER NOT NULL DEFAULT 0
            ) WITHOUT ROWID;

            CREATE TABLE symbol_parameters (
                symbol_id    INTEGER NOT NULL REFERENCES symbols(id) ON DELETE CASCADE,
                position     INTEGER NOT NULL,
                name         TEXT,
                type_text    TEXT,
                type_source  TEXT,
                default_text TEXT,
                kind         TEXT NOT NULL,
                PRIMARY KEY (symbol_id, position)
            ) WITHOUT ROWID;

            UPDATE files SET content_hash = '';
            "#,
        ),
        // A parser may rule out a field as a relation's target (issue #412):
        // `TABLE.items()` on a receiver of unproven type can reach a method
        // or a callable, but a same-named field of an unrelated class is only
        // a name coincidence. `not_field` is 0 on existing rows, which keeps
        // their candidates; every file is reparsed so parsers that set it
        // can.
        M::up(concat!(
            r#"
            ALTER TABLE relations ADD COLUMN not_field INTEGER NOT NULL DEFAULT 0;
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<')
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  "#,
            shadowed_module_predicate!(),
            r#";
            UPDATE files SET content_hash = '';
            "#,
        )),
        // A call qualified by a type also reaches a method an ancestor
        // declares (issue #479): each supertype is the target of an
        // `extends`/`implements` relation stored for a type of that name and
        // language, walked up to 8 levels, and the nearest level that
        // declares a member of that name wins (an override shadows what it
        // inherits; the type's own members are level 0). A `target_module`
        // then pins the qualifier type, not the ancestor (a PHP `$this->m()`
        // reaches a trait of another namespace). Stored rows are unchanged,
        // so nothing is reparsed.
        M::up(concat!(
            r#"
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // A method reached through an inline module and its type
        // (`inner::Thing::make()`, issue #478): the method's parent is the
        // type, so the module also matches when the type is declared in
        // that module. The parser's `target_path` still pins the file, so
        // another file's same-named module is no candidate. Stored rows are
        // unchanged, so nothing is reparsed.
        M::up(concat!(
            r#"
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE pt.file_id = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // Declared join points (issue #566): preserve literal framework entry
        // points separately from call relations and reparse existing files.
        M::up(
            r#"
            CREATE TABLE join_points (
                symbol_id INTEGER NOT NULL REFERENCES symbols(id) ON DELETE CASCADE,
                kind      TEXT NOT NULL,
                value     TEXT NOT NULL,
                role      TEXT NOT NULL CHECK (role IN ('declares', 'uses')),
                PRIMARY KEY (symbol_id, kind, value, role)
            ) WITHOUT ROWID;

            UPDATE files SET content_hash = '';
            "#,
        ),
        // Matching join points across files (issue #561, ADR-038): a use
        // keeps where it is written, so the relation made from it points at
        // the exact line, and a relation made by that pass is marked with
        // its join kind so the next run can replace it. Every file is
        // reparsed so parsers that now extract uses and axum or Express
        // routes can record them.
        M::up(
            r#"
            ALTER TABLE join_points ADD COLUMN line INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE join_points ADD COLUMN column INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE join_points ADD COLUMN byte_len INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE relations ADD COLUMN join_kind TEXT;
            CREATE INDEX idx_join_points_match ON join_points(kind, value, role);
            CREATE INDEX idx_relations_join ON relations(join_kind) WHERE join_kind IS NOT NULL;

            UPDATE files SET content_hash = '';
            "#,
        ),
        // A supertype in C# and C++ is a type (issue #388): a constructor
        // spelled like its class, or a same-named function or field, is no
        // candidate of an `extends`/`implements` relation. Other languages keep
        // them (a JS class extends a constructor function, a Python class a
        // variable). Stored rows are unchanged, so nothing is reparsed.
        M::up(concat!(
            r#"
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE pt.file_id = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND NOT (r.kind IN ('extends', 'implements')
                           AND sf.language IN ('csharp', 'cpp')
                           AND s.kind IN ('method', 'function', 'field', 'variable', 'constant'))
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // A function declared inside another function or method is reachable
        // by name only from its own file (issue #376, ADR-040): another file's
        // relation does not get it as a candidate. Containment is by span: the
        // enclosing one starts first and ends on a later line, or both lie on
        // one line and its bytes cover the inner one (a minified bundle). A
        // span that ends on the same later line is ambiguous and kept. Stored
        // rows are unchanged, so nothing is reparsed.
        M::up(concat!(
            r#"
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE pt.file_id = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND NOT (r.kind IN ('extends', 'implements')
                           AND sf.language IN ('csharp', 'cpp')
                           AND s.kind IN ('method', 'function', 'field', 'variable', 'constant'))
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  AND (sf.id = cf.id
                       OR s.kind <> 'function'
                       OR s.end_line IS NULL
                       OR NOT EXISTS (
                           SELECT 1 FROM symbols p
                           WHERE p.file_id = s.file_id
                             AND p.id <> s.id
                             AND p.kind IN ('function', 'method')
                             AND (p.line < s.line
                                  OR (p.line = s.line AND p.column < s.column))
                             AND (p.end_line > s.end_line
                                  OR (p.line = s.line AND p.end_line = s.line
                                      AND s.end_line = s.line
                                      AND p.column + p.byte_len >= s.column + s.byte_len))))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // A name the source writes with no receiver never reaches a member of
        // a type in JS/TS (issue #395, ADR-041): `f()`, `new Repo()`,
        // `<Button />`, a type `Paid` or `import { f }` names a top-level
        // binding, so a method or field is no candidate. `top_level` is 0 on
        // existing rows, which keeps their candidates; every file is reparsed
        // so the JS/TS parser can set it.
        M::up(concat!(
            r#"
            ALTER TABLE relations ADD COLUMN top_level INTEGER NOT NULL DEFAULT 0;
            DROP VIEW relation_candidates;
            UPDATE files SET content_hash = '';
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE pt.file_id = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.top_level = 0 OR s.kind NOT IN ('method', 'field'))
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND NOT (r.kind IN ('extends', 'implements')
                           AND sf.language IN ('csharp', 'cpp')
                           AND s.kind IN ('method', 'function', 'field', 'variable', 'constant'))
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  AND (sf.id = cf.id
                       OR s.kind <> 'function'
                       OR s.end_line IS NULL
                       OR NOT EXISTS (
                           SELECT 1 FROM symbols p
                           WHERE p.file_id = s.file_id
                             AND p.id <> s.id
                             AND p.kind IN ('function', 'method')
                             AND (p.line < s.line
                                  OR (p.line = s.line AND p.column < s.column))
                             AND (p.end_line > s.end_line
                                  OR (p.line = s.line AND p.end_line = s.line
                                      AND s.end_line = s.line
                                      AND p.column + p.byte_len >= s.column + s.byte_len))))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // A parser may mark a symbol that only its own file can name (issue
        // #446, ADR-042): a C# `using Alias = T;` is visible in its file or
        // namespace block only, so another file's relation does not get it as
        // a candidate. `file_scoped` is 0 on existing rows; every file is
        // reparsed so parsers that mark symbols can.
        M::up(concat!(
            r#"
            ALTER TABLE symbols ADD COLUMN file_scoped INTEGER NOT NULL DEFAULT 0;
            DROP VIEW relation_candidates;
            UPDATE files SET content_hash = '';
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE pt.file_id = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0)
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.top_level = 0 OR s.kind NOT IN ('method', 'field'))
                  AND (s.file_scoped = 0 OR sf.id = cf.id)
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND NOT (r.kind IN ('extends', 'implements')
                           AND sf.language IN ('csharp', 'cpp')
                           AND s.kind IN ('method', 'function', 'field', 'variable', 'constant'))
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  AND (sf.id = cf.id
                       OR s.kind <> 'function'
                       OR s.end_line IS NULL
                       OR NOT EXISTS (
                           SELECT 1 FROM symbols p
                           WHERE p.file_id = s.file_id
                             AND p.id <> s.id
                             AND p.kind IN ('function', 'method')
                             AND (p.line < s.line
                                  OR (p.line = s.line AND p.column < s.column))
                             AND (p.end_line > s.end_line
                                  OR (p.line = s.line AND p.end_line = s.line
                                      AND s.end_line = s.line
                                      AND p.column + p.byte_len >= s.column + s.byte_len))))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // Cargo package names and literal TypeScript aliases add module evidence (#374, #563).
        M::up(concat!(
            r#"
            CREATE TABLE cargo_packages (
                manifest_path TEXT PRIMARY KEY,
                directory TEXT NOT NULL,
                crate_name TEXT NOT NULL
            );
            CREATE INDEX idx_cargo_packages_name ON cargo_packages(crate_name);
            CREATE TABLE ts_configs (manifest_path TEXT PRIMARY KEY, directory TEXT NOT NULL, error TEXT);
            CREATE TABLE ts_paths (
                manifest_path TEXT NOT NULL REFERENCES ts_configs(manifest_path) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                pattern TEXT NOT NULL,
                target TEXT NOT NULL,
                PRIMARY KEY (manifest_path, position)
            );
            CREATE TABLE ts_config_parents (
                manifest_path TEXT NOT NULL REFERENCES ts_configs(manifest_path) ON DELETE CASCADE,
                parent_path TEXT NOT NULL,
                PRIMARY KEY (manifest_path, parent_path)
            );
            CREATE INDEX idx_ts_config_parents_parent ON ts_config_parents(parent_path);
            CREATE VIEW ts_alias_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id AND cf.language = 'javascript_typescript'
                JOIN ts_configs config ON (config.directory = '' OR substr(cf.relative_path, 1, length(config.directory) + 1) = config.directory || '/')
                JOIN ts_paths mapping ON mapping.manifest_path = config.manifest_path
                JOIN files sf ON sf.language = 'javascript_typescript'
                JOIN symbols s ON s.file_id = sf.id AND s.kind = 'module'
                WHERE r.targets_parsed = 1 AND r.external = 0 AND r.kind = 'imports'
                  AND r.target_kind = 'module' AND substr(r.module, 1, 2) = '@/'
                  AND NOT EXISTS (SELECT 1 FROM ts_configs nearer
                      WHERE length(nearer.directory) > length(config.directory)
                        AND (config.directory = '' OR substr(nearer.directory, 1, length(config.directory) + 1) = config.directory || '/')
                        AND substr(cf.relative_path, 1, length(nearer.directory) + 1) = nearer.directory || '/')
                  AND substr(r.module, 1, instr(mapping.pattern, '*') - 1) = substr(mapping.pattern, 1, instr(mapping.pattern, '*') - 1)
                  AND substr(r.module, length(r.module) - length(mapping.pattern) + instr(mapping.pattern, '*') + 1) = substr(mapping.pattern, instr(mapping.pattern, '*') + 1)
                  AND length(r.module) >= length(mapping.pattern) - 1
                  AND sf.relative_path IN (
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)),
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.ts',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.tsx',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.js',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.jsx',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '/index.ts',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '/index.js'
                  );
            UPDATE files SET content_hash = '' WHERE language = 'javascript_typescript';
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                    UNION ALL
                    SELECT symbol_id FROM ts_alias_candidates
                    WHERE relation_id = r.id AND substr(r.module, 1, 2) = '@/'
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND ((substr(r.module, 1, 2) = '@/'
                        AND s.id IN (SELECT symbol_id FROM ts_alias_candidates
                                     WHERE relation_id = r.id))
                  OR (r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL OR sf.relative_path = r.target_path)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE pt.file_id = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0
                       OR (cf.language = 'rust' AND EXISTS (
                           SELECT 1 FROM cargo_packages cp
                           WHERE cp.crate_name = r.module
                             AND (cp.directory = '' OR substr(sf.relative_path, 1, length(cp.directory) + 1) = cp.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cp.directory)
                                   AND (cp.directory = '' OR substr(nested.directory, 1, length(cp.directory) + 1) = cp.directory || '/')
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       )))
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.top_level = 0 OR s.kind NOT IN ('method', 'field'))
                  AND (s.file_scoped = 0 OR sf.id = cf.id)
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND NOT (r.kind IN ('extends', 'implements')
                           AND sf.language IN ('csharp', 'cpp')
                           AND s.kind IN ('method', 'function', 'field', 'variable', 'constant'))
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  AND (sf.id = cf.id
                       OR s.kind <> 'function'
                       OR s.end_line IS NULL
                       OR NOT EXISTS (
                           SELECT 1 FROM symbols p
                           WHERE p.file_id = s.file_id
                             AND p.id <> s.id
                             AND p.kind IN ('function', 'method')
                             AND (p.line < s.line
                                  OR (p.line = s.line AND p.column < s.column))
                             AND (p.end_line > s.end_line
                                  OR (p.line = s.line AND p.end_line = s.line
                                      AND s.end_line = s.line
                                      AND p.column + p.byte_len >= s.column + s.byte_len))))))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // A root-relative web URL resolves under the web root its app's
        // framework declares, not always `public/` (#567, ADR-044).
        M::up(concat!(
            r#"
            ALTER TABLE relations ADD COLUMN web_app TEXT;
            CREATE TABLE web_roots (
                manifest_path TEXT PRIMARY KEY,
                directory TEXT NOT NULL,
                root TEXT NOT NULL
            );
            CREATE INDEX idx_web_roots_directory ON web_roots(directory);
            UPDATE files SET content_hash = '' WHERE language IN ('html', 'css');
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                    UNION ALL
                    SELECT symbol_id FROM ts_alias_candidates
                    WHERE relation_id = r.id AND substr(r.module, 1, 2) = '@/'
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND ((substr(r.module, 1, 2) = '@/'
                        AND s.id IN (SELECT symbol_id FROM ts_alias_candidates
                                     WHERE relation_id = r.id))
                  OR (r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL
                       OR sf.relative_path = CASE
                           WHEN r.web_app IS NULL THEN r.target_path
                           ELSE COALESCE(
                               (SELECT CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || w.root || '/'
                                FROM (SELECT wr.root, 2 AS rank FROM web_roots wr
                                      WHERE wr.directory = r.web_app
                                      UNION ALL
                                      SELECT 'static', 1 FROM files cfg
                                      WHERE cfg.relative_path IN (
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.js',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.ts',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.mjs',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.cjs')) w
                                ORDER BY w.rank DESC LIMIT 1)
                               || substr(r.target_path, length(CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END) + 8),
                               r.target_path)
                       END)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE pt.file_id = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0
                       OR (cf.language = 'rust' AND EXISTS (
                           SELECT 1 FROM cargo_packages cp
                           WHERE cp.crate_name = r.module
                             AND (cp.directory = '' OR substr(sf.relative_path, 1, length(cp.directory) + 1) = cp.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cp.directory)
                                   AND (cp.directory = '' OR substr(nested.directory, 1, length(cp.directory) + 1) = cp.directory || '/')
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       )))
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.top_level = 0 OR s.kind NOT IN ('method', 'field'))
                  AND (s.file_scoped = 0 OR sf.id = cf.id)
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND NOT (r.kind IN ('extends', 'implements')
                           AND sf.language IN ('csharp', 'cpp')
                           AND s.kind IN ('method', 'function', 'field', 'variable', 'constant'))
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  AND (sf.id = cf.id
                       OR s.kind <> 'function'
                       OR s.end_line IS NULL
                       OR NOT EXISTS (
                           SELECT 1 FROM symbols p
                           WHERE p.file_id = s.file_id
                             AND p.id <> s.id
                             AND p.kind IN ('function', 'method')
                             AND (p.line < s.line
                                  OR (p.line = s.line AND p.column < s.column))
                             AND (p.end_line > s.end_line
                                  OR (p.line = s.line AND p.end_line = s.line
                                      AND s.end_line = s.line
                                      AND p.column + p.byte_len >= s.column + s.byte_len))))))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // A `#…` import resolves through the nearest package.json
        // `imports` map (#563, ADR-045).
        M::up(concat!(
            r#"
            CREATE TABLE package_manifests (
                manifest_path TEXT PRIMARY KEY,
                directory TEXT NOT NULL
            );
            CREATE TABLE package_imports (
                manifest_path TEXT NOT NULL,
                position INTEGER NOT NULL,
                pattern TEXT NOT NULL,
                target TEXT NOT NULL,
                PRIMARY KEY (manifest_path, position)
            );
            DROP VIEW relation_candidates;
            DROP VIEW ts_alias_candidates;
            CREATE VIEW ts_alias_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id AND cf.language = 'javascript_typescript'
                JOIN ts_configs config ON (config.directory = '' OR substr(cf.relative_path, 1, length(config.directory) + 1) = config.directory || '/')
                JOIN ts_paths mapping ON mapping.manifest_path = config.manifest_path
                JOIN files sf ON sf.language = 'javascript_typescript'
                JOIN symbols s ON s.file_id = sf.id AND s.kind = 'module'
                WHERE r.targets_parsed = 1 AND r.external = 0 AND r.kind = 'imports'
                  AND r.target_kind = 'module' AND substr(r.module, 1, 2) = '@/'
                  AND NOT EXISTS (SELECT 1 FROM ts_configs nearer
                      WHERE length(nearer.directory) > length(config.directory)
                        AND (config.directory = '' OR substr(nearer.directory, 1, length(config.directory) + 1) = config.directory || '/')
                        AND substr(cf.relative_path, 1, length(nearer.directory) + 1) = nearer.directory || '/')
                  AND substr(r.module, 1, instr(mapping.pattern, '*') - 1) = substr(mapping.pattern, 1, instr(mapping.pattern, '*') - 1)
                  AND substr(r.module, length(r.module) - length(mapping.pattern) + instr(mapping.pattern, '*') + 1) = substr(mapping.pattern, instr(mapping.pattern, '*') + 1)
                  AND length(r.module) >= length(mapping.pattern) - 1
                  AND sf.relative_path IN (
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)),
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.ts',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.tsx',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.js',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '.jsx',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '/index.ts',
                      replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) || '/index.js'
                  )
                UNION ALL
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id AND cf.language = 'javascript_typescript'
                JOIN package_manifests package ON (package.directory = '' OR substr(cf.relative_path, 1, length(package.directory) + 1) = package.directory || '/')
                JOIN package_imports mapping ON mapping.manifest_path = package.manifest_path
                JOIN files sf ON sf.language = 'javascript_typescript'
                JOIN symbols s ON s.file_id = sf.id AND s.kind = 'module'
                WHERE r.targets_parsed = 1 AND r.external = 0 AND r.kind = 'imports'
                  AND r.target_kind = 'module' AND substr(r.module, 1, 1) = '#'
                  AND NOT EXISTS (SELECT 1 FROM package_manifests nearer
                      WHERE length(nearer.directory) > length(package.directory)
                        AND (package.directory = '' OR substr(nearer.directory, 1, length(package.directory) + 1) = package.directory || '/')
                        AND substr(cf.relative_path, 1, length(nearer.directory) + 1) = nearer.directory || '/')
                  AND ((instr(mapping.pattern, '*') = 0 AND r.module = mapping.pattern)
                       OR (instr(mapping.pattern, '*') > 0
                           AND substr(r.module, 1, instr(mapping.pattern, '*') - 1) = substr(mapping.pattern, 1, instr(mapping.pattern, '*') - 1)
                           AND substr(r.module, length(r.module) - length(mapping.pattern) + instr(mapping.pattern, '*') + 1) = substr(mapping.pattern, instr(mapping.pattern, '*') + 1)
                           AND length(r.module) >= length(mapping.pattern)))
                  AND sf.relative_path IN (
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END),
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '.ts',
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '.tsx',
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '.js',
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '.jsx',
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '/index.ts',
                      (CASE WHEN instr(mapping.pattern, '*') = 0 THEN mapping.target ELSE replace(mapping.target, '*', substr(r.module, instr(mapping.pattern, '*'), length(r.module) - length(mapping.pattern) + 1)) END) || '/index.js'
                  );
            UPDATE files SET content_hash = '' WHERE language = 'javascript_typescript';
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                    UNION ALL
                    SELECT symbol_id FROM ts_alias_candidates
                    WHERE relation_id = r.id AND (substr(r.module, 1, 2) = '@/' OR substr(r.module, 1, 1) = '#')
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND (((substr(r.module, 1, 2) = '@/' OR substr(r.module, 1, 1) = '#')
                        AND s.id IN (SELECT symbol_id FROM ts_alias_candidates
                                     WHERE relation_id = r.id))
                  OR (r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL
                       OR sf.relative_path = CASE
                           WHEN r.web_app IS NULL THEN r.target_path
                           ELSE COALESCE(
                               (SELECT CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || w.root || '/'
                                FROM (SELECT wr.root, 2 AS rank FROM web_roots wr
                                      WHERE wr.directory = r.web_app
                                      UNION ALL
                                      SELECT 'static', 1 FROM files cfg
                                      WHERE cfg.relative_path IN (
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.js',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.ts',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.mjs',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.cjs')) w
                                ORDER BY w.rank DESC LIMIT 1)
                               || substr(r.target_path, length(CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END) + 8),
                               r.target_path)
                       END)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE pt.file_id = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0
                       OR (cf.language = 'rust' AND EXISTS (
                           SELECT 1 FROM cargo_packages cp
                           WHERE cp.crate_name = r.module
                             AND (cp.directory = '' OR substr(sf.relative_path, 1, length(cp.directory) + 1) = cp.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cp.directory)
                                   AND (cp.directory = '' OR substr(nested.directory, 1, length(cp.directory) + 1) = cp.directory || '/')
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       )))
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.top_level = 0 OR s.kind NOT IN ('method', 'field'))
                  AND (s.file_scoped = 0 OR sf.id = cf.id)
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND NOT (r.kind IN ('extends', 'implements')
                           AND sf.language IN ('csharp', 'cpp')
                           AND s.kind IN ('method', 'function', 'field', 'variable', 'constant'))
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  AND (sf.id = cf.id
                       OR s.kind <> 'function'
                       OR s.end_line IS NULL
                       OR NOT EXISTS (
                           SELECT 1 FROM symbols p
                           WHERE p.file_id = s.file_id
                             AND p.id <> s.id
                             AND p.kind IN ('function', 'method')
                             AND (p.line < s.line
                                  OR (p.line = s.line AND p.column < s.column))
                             AND (p.end_line > s.end_line
                                  OR (p.line = s.line AND p.end_line = s.line
                                      AND s.end_line = s.line
                                      AND p.column + p.byte_len >= s.column + s.byte_len))))))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // A renamed Cargo path dependency (`foo = { package = "bar",
        // path = "../bar" }`) names its crate `foo` (#563, ADR-046).
        M::up(concat!(
            r#"
            CREATE TABLE cargo_renames (
                manifest_path TEXT NOT NULL,
                directory TEXT NOT NULL,
                alias TEXT NOT NULL,
                target_directory TEXT NOT NULL,
                PRIMARY KEY (manifest_path, alias)
            );
            CREATE INDEX idx_cargo_renames_alias ON cargo_renames(alias);
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                    UNION ALL
                    SELECT symbol_id FROM ts_alias_candidates
                    WHERE relation_id = r.id AND (substr(r.module, 1, 2) = '@/' OR substr(r.module, 1, 1) = '#')
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND (((substr(r.module, 1, 2) = '@/' OR substr(r.module, 1, 1) = '#')
                        AND s.id IN (SELECT symbol_id FROM ts_alias_candidates
                                     WHERE relation_id = r.id))
                  OR (r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL
                       OR sf.relative_path = CASE
                           WHEN r.web_app IS NULL THEN r.target_path
                           ELSE COALESCE(
                               (SELECT CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || w.root || '/'
                                FROM (SELECT wr.root, 2 AS rank FROM web_roots wr
                                      WHERE wr.directory = r.web_app
                                      UNION ALL
                                      SELECT 'static', 1 FROM files cfg
                                      WHERE cfg.relative_path IN (
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.js',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.ts',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.mjs',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.cjs')) w
                                ORDER BY w.rank DESC LIMIT 1)
                               || substr(r.target_path, length(CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END) + 8),
                               r.target_path)
                       END)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE pt.file_id = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0
                       OR (cf.language = 'rust' AND EXISTS (
                           SELECT 1 FROM cargo_packages cp
                           WHERE cp.crate_name = r.module
                             AND (cp.directory = '' OR substr(sf.relative_path, 1, length(cp.directory) + 1) = cp.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cp.directory)
                                   AND (cp.directory = '' OR substr(nested.directory, 1, length(cp.directory) + 1) = cp.directory || '/')
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       ))
                       OR (cf.language = 'rust' AND EXISTS (
                           SELECT 1 FROM cargo_renames cr
                           WHERE cr.alias = r.module
                             AND (cr.directory = '' OR substr(cf.relative_path, 1, length(cr.directory) + 1) = cr.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cr.directory)
                                   AND (cr.directory = '' OR substr(nested.directory, 1, length(cr.directory) + 1) = cr.directory || '/')
                                   AND substr(cf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                             AND substr(sf.relative_path, 1, length(cr.target_directory) + 1) = cr.target_directory || '/'
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cr.target_directory)
                                   AND substr(nested.directory, 1, length(cr.target_directory) + 1) = cr.target_directory || '/'
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       )))
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.top_level = 0 OR s.kind NOT IN ('method', 'field'))
                  AND (s.file_scoped = 0 OR sf.id = cf.id)
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND NOT (r.kind IN ('extends', 'implements')
                           AND sf.language IN ('csharp', 'cpp')
                           AND s.kind IN ('method', 'function', 'field', 'variable', 'constant'))
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  AND (sf.id = cf.id
                       OR s.kind <> 'function'
                       OR s.end_line IS NULL
                       OR NOT EXISTS (
                           SELECT 1 FROM symbols p
                           WHERE p.file_id = s.file_id
                             AND p.id <> s.id
                             AND p.kind IN ('function', 'method')
                             AND (p.line < s.line
                                  OR (p.line = s.line AND p.column < s.column))
                             AND (p.end_line > s.end_line
                                  OR (p.line = s.line AND p.end_line = s.line
                                      AND s.end_line = s.line
                                      AND p.column + p.byte_len >= s.column + s.byte_len))))))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // A quoted C/C++ include also resolves under the include
        // directories a CMakeLists.txt declares (#563, ADR-047).
        M::up(concat!(
            r#"
            ALTER TABLE relations ADD COLUMN include_spec TEXT;
            CREATE TABLE include_dirs (
                manifest_path TEXT NOT NULL,
                directory TEXT NOT NULL,
                position INTEGER NOT NULL,
                include_path TEXT NOT NULL,
                PRIMARY KEY (manifest_path, position)
            );
            UPDATE files SET content_hash = '' WHERE language = 'cpp';
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                    UNION ALL
                    SELECT symbol_id FROM ts_alias_candidates
                    WHERE relation_id = r.id AND (substr(r.module, 1, 2) = '@/' OR substr(r.module, 1, 1) = '#')
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND (((substr(r.module, 1, 2) = '@/' OR substr(r.module, 1, 1) = '#')
                        AND s.id IN (SELECT symbol_id FROM ts_alias_candidates
                                     WHERE relation_id = r.id))
                  OR (r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL
                       OR (r.include_spec IS NOT NULL
                           AND NOT EXISTS (SELECT 1 FROM files beside WHERE beside.relative_path = r.target_path)
                           AND EXISTS (SELECT 1 FROM include_dirs d
                               WHERE (d.directory = '' OR substr(cf.relative_path, 1, length(d.directory) + 1) = d.directory || '/')
                                 AND sf.relative_path = CASE WHEN d.include_path = '' THEN '' ELSE d.include_path || '/' END || r.include_spec))
                       OR sf.relative_path = CASE
                           WHEN r.web_app IS NULL THEN r.target_path
                           ELSE COALESCE(
                               (SELECT CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || w.root || '/'
                                FROM (SELECT wr.root, 2 AS rank FROM web_roots wr
                                      WHERE wr.directory = r.web_app
                                      UNION ALL
                                      SELECT 'static', 1 FROM files cfg
                                      WHERE cfg.relative_path IN (
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.js',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.ts',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.mjs',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.cjs')) w
                                ORDER BY w.rank DESC LIMIT 1)
                               || substr(r.target_path, length(CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END) + 8),
                               r.target_path)
                       END)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE pt.file_id = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0
                       OR (cf.language = 'rust' AND EXISTS (
                           SELECT 1 FROM cargo_packages cp
                           WHERE cp.crate_name = r.module
                             AND (cp.directory = '' OR substr(sf.relative_path, 1, length(cp.directory) + 1) = cp.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cp.directory)
                                   AND (cp.directory = '' OR substr(nested.directory, 1, length(cp.directory) + 1) = cp.directory || '/')
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       ))
                       OR (cf.language = 'rust' AND EXISTS (
                           SELECT 1 FROM cargo_renames cr
                           WHERE cr.alias = r.module
                             AND (cr.directory = '' OR substr(cf.relative_path, 1, length(cr.directory) + 1) = cr.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cr.directory)
                                   AND (cr.directory = '' OR substr(nested.directory, 1, length(cr.directory) + 1) = cr.directory || '/')
                                   AND substr(cf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                             AND substr(sf.relative_path, 1, length(cr.target_directory) + 1) = cr.target_directory || '/'
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cr.target_directory)
                                   AND substr(nested.directory, 1, length(cr.target_directory) + 1) = cr.target_directory || '/'
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       )))
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.top_level = 0 OR s.kind NOT IN ('method', 'field'))
                  AND (s.file_scoped = 0 OR sf.id = cf.id)
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND NOT (r.kind IN ('extends', 'implements')
                           AND sf.language IN ('csharp', 'cpp')
                           AND s.kind IN ('method', 'function', 'field', 'variable', 'constant'))
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  AND (sf.id = cf.id
                       OR s.kind <> 'function'
                       OR s.end_line IS NULL
                       OR NOT EXISTS (
                           SELECT 1 FROM symbols p
                           WHERE p.file_id = s.file_id
                             AND p.id <> s.id
                             AND p.kind IN ('function', 'method')
                             AND (p.line < s.line
                                  OR (p.line = s.line AND p.column < s.column))
                             AND (p.end_line > s.end_line
                                  OR (p.line = s.line AND p.end_line = s.line
                                      AND s.end_line = s.line
                                      AND p.column + p.byte_len >= s.column + s.byte_len))))))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // A named import from a bare specifier resolves inside the
        // workspace package of that name (#563, ADR-048).
        M::up(concat!(
            r#"
            ALTER TABLE relations ADD COLUMN package TEXT;
            ALTER TABLE package_manifests ADD COLUMN name TEXT;
            CREATE INDEX idx_package_manifests_name ON package_manifests(name);
            UPDATE files SET content_hash = '' WHERE language = 'javascript_typescript';
            DROP VIEW relation_candidates;
            "#,
            r#"CREATE VIEW relation_candidates AS
                SELECT r.id AS relation_id, s.id AS symbol_id
                FROM relations r
                JOIN symbols caller ON caller.id = r.from_symbol_id
                JOIN files cf ON cf.id = caller.file_id
                JOIN symbols s ON s.id IN (
                    SELECT id FROM symbols WHERE name = r.to_name
                    UNION ALL
                    SELECT symbol_id FROM symbol_aliases
                    WHERE alias = r.to_name AND r.target_kind = 'module'
                      AND r.target_path IS NULL
                    UNION ALL
                    SELECT symbol_id FROM ts_alias_candidates
                    WHERE relation_id = r.id AND (substr(r.module, 1, 2) = '@/' OR substr(r.module, 1, 1) = '#')
                )
                CROSS JOIN files sf ON sf.id = s.file_id
                WHERE r.targets_parsed = 1
                  AND (((substr(r.module, 1, 2) = '@/' OR substr(r.module, 1, 1) = '#')
                        AND s.id IN (SELECT symbol_id FROM ts_alias_candidates
                                     WHERE relation_id = r.id))
                  OR (r.to_name IN (SELECT s.name
                                    UNION ALL
                                    SELECT alias FROM symbol_aliases
                                    WHERE symbol_id = s.id)
                  AND r.external = 0
                  AND sf.language = COALESCE(r.target_language, cf.language)
                  AND (r.qualifier IS NULL
                       OR s.parent = r.qualifier
                       OR substr(s.parent, 1, length(r.qualifier) + 1) = r.qualifier || '<'
                       OR (EXISTS (SELECT 1 FROM relations sr
                                       WHERE sr.to_name = s.parent
                                         AND sr.kind IN ('extends', 'implements'))
                           AND NOT EXISTS (SELECT 1 FROM symbols own
                                           JOIN files ownf ON ownf.id = own.file_id
                                           WHERE own.name = r.to_name
                                             AND own.parent = r.qualifier
                                             AND ownf.language = sf.language)
                           AND s.parent IN (
                           WITH RECURSIVE ancestors(name, depth) AS (
                               SELECT r.qualifier, 0
                               UNION
                               SELECT ir.to_name, a.depth + 1
                               FROM ancestors a
                               JOIN symbols t ON t.name = a.name
                               JOIN files tf ON tf.id = t.file_id
                                            AND tf.language = sf.language
                               JOIN relations ir ON ir.from_symbol_id = t.id
                                                AND ir.kind IN ('extends', 'implements')
                               WHERE a.depth < 8
                           )
                           SELECT a.name FROM ancestors a
                           WHERE a.depth > 0
                             AND NOT EXISTS (SELECT 1 FROM ancestors b
                                             JOIN symbols own ON own.parent = b.name
                                                             AND own.name = r.to_name
                                             JOIN files ownf ON ownf.id = own.file_id
                                                            AND ownf.language = sf.language
                                             WHERE b.depth < a.depth))))
                  AND (r.target_path IS NULL
                       OR (r.include_spec IS NOT NULL
                           AND NOT EXISTS (SELECT 1 FROM files beside WHERE beside.relative_path = r.target_path)
                           AND EXISTS (SELECT 1 FROM include_dirs d
                               WHERE (d.directory = '' OR substr(cf.relative_path, 1, length(d.directory) + 1) = d.directory || '/')
                                 AND sf.relative_path = CASE WHEN d.include_path = '' THEN '' ELSE d.include_path || '/' END || r.include_spec))
                       OR sf.relative_path = CASE
                           WHEN r.web_app IS NULL THEN r.target_path
                           ELSE COALESCE(
                               (SELECT CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || w.root || '/'
                                FROM (SELECT wr.root, 2 AS rank FROM web_roots wr
                                      WHERE wr.directory = r.web_app
                                      UNION ALL
                                      SELECT 'static', 1 FROM files cfg
                                      WHERE cfg.relative_path IN (
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.js',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.ts',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.mjs',
                                          CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END || 'svelte.config.cjs')) w
                                ORDER BY w.rank DESC LIMIT 1)
                               || substr(r.target_path, length(CASE WHEN r.web_app = '' THEN '' ELSE r.web_app || '/' END) + 8),
                               r.target_path)
                       END)
                  AND (r.module IS NULL
                       OR s.parent = r.module
                       OR EXISTS (SELECT 1 FROM symbols pt
                                  WHERE pt.file_id = s.file_id AND pt.name = s.parent
                                    AND pt.parent = r.module)
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '/') > 0
                       OR instr('/' || replace(sf.relative_path, '-', '_'), '/' || r.module || '.') > 0
                       OR (cf.language = 'rust' AND EXISTS (
                           SELECT 1 FROM cargo_packages cp
                           WHERE cp.crate_name = r.module
                             AND (cp.directory = '' OR substr(sf.relative_path, 1, length(cp.directory) + 1) = cp.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cp.directory)
                                   AND (cp.directory = '' OR substr(nested.directory, 1, length(cp.directory) + 1) = cp.directory || '/')
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       ))
                       OR (cf.language = 'rust' AND EXISTS (
                           SELECT 1 FROM cargo_renames cr
                           WHERE cr.alias = r.module
                             AND (cr.directory = '' OR substr(cf.relative_path, 1, length(cr.directory) + 1) = cr.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cr.directory)
                                   AND (cr.directory = '' OR substr(nested.directory, 1, length(cr.directory) + 1) = cr.directory || '/')
                                   AND substr(cf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                             AND substr(sf.relative_path, 1, length(cr.target_directory) + 1) = cr.target_directory || '/'
                             AND NOT EXISTS (SELECT 1 FROM cargo_packages nested
                                 WHERE length(nested.directory) > length(cr.target_directory)
                                   AND substr(nested.directory, 1, length(cr.target_directory) + 1) = cr.target_directory || '/'
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       ))
                       OR (r.package IS NOT NULL AND EXISTS (
                           SELECT 1 FROM package_manifests pm
                           WHERE pm.name = r.package
                             AND (pm.directory = '' OR substr(sf.relative_path, 1, length(pm.directory) + 1) = pm.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM package_manifests nested
                                 WHERE length(nested.directory) > length(pm.directory)
                                   AND (pm.directory = '' OR substr(nested.directory, 1, length(pm.directory) + 1) = pm.directory || '/')
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')
                       )))
                  AND (r.package IS NULL
                       OR NOT EXISTS (SELECT 1 FROM package_manifests named WHERE named.name = r.package)
                       OR EXISTS (SELECT 1 FROM package_manifests pm
                           WHERE pm.name = r.package
                             AND (pm.directory = '' OR substr(sf.relative_path, 1, length(pm.directory) + 1) = pm.directory || '/')
                             AND NOT EXISTS (SELECT 1 FROM package_manifests nested
                                 WHERE length(nested.directory) > length(pm.directory)
                                   AND (pm.directory = '' OR substr(nested.directory, 1, length(pm.directory) + 1) = pm.directory || '/')
                                   AND substr(sf.relative_path, 1, length(nested.directory) + 1) = nested.directory || '/')))
                  AND (r.member = 0 OR s.kind = 'method')
                  AND (r.not_field = 0 OR s.kind <> 'field')
                  AND (r.top_level = 0 OR s.kind NOT IN ('method', 'field'))
                  AND (s.file_scoped = 0 OR sf.id = cf.id)
                  AND (r.target_kind IS NULL OR s.kind = r.target_kind)
                  AND (r.target_module IS NULL
                       OR EXISTS (SELECT 1 FROM symbols m
                                  WHERE m.file_id = s.file_id AND m.kind = 'module'
                                    AND (m.name = r.target_module
                                         OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                    WHERE a.symbol_id = m.id
                                                      AND a.alias = r.target_module)))
                       OR (s.parent IS NOT r.qualifier
                           AND EXISTS (SELECT 1 FROM symbols qt
                                       JOIN symbols m ON m.file_id = qt.file_id
                                                     AND m.kind = 'module'
                                       WHERE qt.name = r.qualifier
                                         AND qt.parent IS NULL
                                         AND (m.name = r.target_module
                                              OR EXISTS (SELECT 1 FROM symbol_aliases a
                                                         WHERE a.symbol_id = m.id
                                                           AND a.alias = r.target_module)))))
                  AND NOT (r.kind = 'calls' AND s.kind = 'module')
                  AND NOT (r.kind IN ('extends', 'implements')
                           AND sf.language IN ('csharp', 'cpp')
                           AND s.kind IN ('method', 'function', 'field', 'variable', 'constant'))
                  AND (sf.id = cf.id
                       OR s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM symbols p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent
                                        AND p.kind IN ('function', 'method'))
                       OR EXISTS (SELECT 1 FROM symbols p
                                  WHERE p.file_id = s.file_id AND p.name = s.parent
                                    AND p.kind NOT IN ('function', 'method', 'variable',
                                                       'constant', 'field')))
                  AND (sf.id = cf.id
                       OR s.kind <> 'function'
                       OR s.end_line IS NULL
                       OR NOT EXISTS (
                           SELECT 1 FROM symbols p
                           WHERE p.file_id = s.file_id
                             AND p.id <> s.id
                             AND p.kind IN ('function', 'method')
                             AND (p.line < s.line
                                  OR (p.line = s.line AND p.column < s.column))
                             AND (p.end_line > s.end_line
                                  OR (p.line = s.line AND p.end_line = s.line
                                      AND s.end_line = s.line
                                      AND p.column + p.byte_len >= s.column + s.byte_len))))))
                  "#,
            shadowed_module_predicate!(),
            ";",
        )),
        // 32: `@` alias of a Vite or webpack config's `resolve.alias`, merged with
        // tsconfig `paths` (a tsconfig mapping of the same pattern wins;
        // #563, ADR-050). Vite configs are reparsed to fill the table.
        M::up(concat!(
            r#"
            CREATE TABLE vite_aliases (
                file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
                directory TEXT NOT NULL,
                pattern TEXT NOT NULL,
                target TEXT NOT NULL,
                PRIMARY KEY (file_id, pattern)
            );
            UPDATE files SET content_hash = '' WHERE language = 'javascript_typescript'
                AND (relative_path LIKE 'vite.config.%' OR relative_path LIKE '%/vite.config.%'
                     OR relative_path LIKE 'webpack.config.%' OR relative_path LIKE '%/webpack.config.%');
            DROP VIEW ts_alias_candidates;
            CREATE VIEW ts_alias_candidates AS
"#,
            ts_alias_select!("sf.language", "s.kind", ""),
            ";
            ",
        )),
        // 33: a relation that pins its target's file may name the symbol by
        // a parser-declared alias (ADR-051): a Godot scene names the script
        // it attaches by file (`hero`), while the script's class is named by
        // `class_name Hero`. Before, an alias fed module lookups only. The
        // file pin still applies, so no other file's symbol is offered.
        // GDScript files are reparsed to record the aliases.
        M::up(concat!(
            r#"
            UPDATE files SET content_hash = '' WHERE language = 'gdscript';
            DROP VIEW relation_candidates;
            "#,
            candidates_view_33_head!(),
            candidates_view_33_tail!(),
            shadowed_module_predicate!(),
            ";",
        )),
        // 34: a Rust test attribute (`#[test]`, `#[tokio::test]`) is a test
        // join point (issue #630), the declared evidence affected-test lists
        // give first. Rust files are reparsed to record them.
        M::up("UPDATE files SET content_hash = '' WHERE language = 'rust';"),
        // 35: each file has a role (issue #634): production, test, fixture
        // or generated. A relation from a production file that names its
        // target by name alone (no path, module, qualifier or package) no
        // longer offers a candidate in a fixture: sample input sharing a
        // name with real code (a fixture's `parse`) made the relation
        // ambiguous or resolved it into the sample. Every file is reparsed
        // to record its role.
        M::up(concat!(
            r#"
            ALTER TABLE files ADD COLUMN role TEXT NOT NULL DEFAULT 'production';
            UPDATE files SET content_hash = '';
            DROP VIEW relation_candidates;
            "#,
            candidates_view_33_head!(),
            fixture_role_predicate!(),
            candidates_view_33_tail!(),
            shadowed_module_predicate!(),
            ";",
        )),
        // 36: path catalog (#629, ADR-052). One row per walked, non-excluded
        // file, keyed by the same canonical relative path as `files`, with
        // its category, canonical format, the evidence for them and the
        // change signals that let an unchanged file skip reclassification.
        // Filled by the next reindex; no content hash is invalidated.
        M::up(
            r#"
            CREATE TABLE path_catalog (
                relative_path TEXT PRIMARY KEY,
                category      TEXT NOT NULL,
                format        TEXT NOT NULL,
                evidence      TEXT NOT NULL,
                note          TEXT,
                size_bytes    INTEGER,
                modified_ns   INTEGER NOT NULL,
                rules         TEXT NOT NULL
            );
            CREATE INDEX idx_path_catalog_category ON path_catalog(category, relative_path);
            CREATE INDEX idx_path_catalog_format ON path_catalog(format, relative_path);
            "#,
        ),
        // 37: parameters are symbols too (`variable`s of their function),
        // so a function's local or parameter is a candidate only for a
        // relation written inside that function: `self.key(row)` in one
        // method no longer offers another method's parameter `key`.
        M::up(concat!(
            "DROP VIEW relation_candidates;\n",
            candidates_view_33_head!(),
            fixture_role_predicate!(),
            local_scope_predicate!(),
            candidates_view_33_tail!(),
            shadowed_module_predicate!(),
            ";",
        )),
        // 38: the same candidates, found faster: a TS/JS `@/`/`#` alias
        // import checks its alias target per candidate instead of listing
        // them all again for each same-named symbol. Nothing is reparsed.
        M::up(concat!(
            "DROP VIEW relation_candidates;\n",
            candidates_view_38_head!(),
            fixture_role_predicate!(),
            local_scope_predicate!(),
            candidates_view_33_tail!(),
            shadowed_module_predicate!(),
            ";",
        )),
        // 39: the parent-type module check looks the parent up by name
        // only (`+` keeps SQLite off the file index). Unreleased, and
        // superseded by 40: a parent name shared by many files made it
        // slower than the file scan it replaced.
        M::up(concat!(
            "DROP VIEW relation_candidates;\n",
            candidates_view_38_head!("+pt.file_id"),
            fixture_role_predicate!(),
            local_scope_predicate!(),
            candidates_view_33_tail!(),
            shadowed_module_predicate!(),
            ";",
        )),
        // 40: the candidates view of 38 again, with `symbols(name, file_id)`
        // in place of `symbols(name)`, so the parent-type check finds the
        // parent by both name and file. The new index still serves
        // every lookup by name alone. Nothing is reparsed.
        M::up(concat!(
            "DROP VIEW relation_candidates;\n",
            candidates_view_38_head!(),
            fixture_role_predicate!(),
            local_scope_predicate!(),
            candidates_view_33_tail!(),
            shadowed_module_predicate!(),
            ";\n",
            "DROP INDEX idx_symbols_name;\n",
            "CREATE INDEX idx_symbols_name_file ON symbols(name, file_id);",
        )),
        // 41: a syntax-error issue remembers the hash of the content that
        // failed, since the file keeps no `files` row to hold it. An
        // unchanged broken file is then not parsed again on every reindex.
        // Old issues get a NULL hash and are parsed once more.
        M::up("ALTER TABLE index_issues ADD COLUMN content_hash TEXT;"),
        // 42: `relation_candidates` becomes a stored table (ADR-056). The
        // view moves to `relation_candidates_view` and stays as the oracle
        // the table must equal. The table is filled by the next reindex
        // (`ready` is absent from the state table until then), which keeps
        // it in step with every later one.
        M::up(concat!(
            "DROP VIEW relation_candidates;\n",
            candidates_view_38_head!(
                "pt.file_id",
                "CREATE VIEW relation_candidates_view AS",
                same_name_symbols!(),
                ancestor_names!()
            ),
            fixture_role_predicate!(),
            local_scope_predicate!(),
            candidates_view_33_tail!(),
            shadowed_module_predicate!(),
            ";\n",
            r#"
            -- A candidate set is stored once however many relations share it:
            -- on a large project a few ten thousand distinct sets serve a few
            -- hundred thousand relations. `hash` identifies a set by its
            -- sorted symbol ids.
            CREATE TABLE candidate_sets (
                id   INTEGER PRIMARY KEY,
                hash BLOB NOT NULL UNIQUE
            );
            CREATE TABLE candidate_set_members (
                set_id    INTEGER NOT NULL REFERENCES candidate_sets(id) ON DELETE CASCADE,
                symbol_id INTEGER NOT NULL REFERENCES symbols(id) ON DELETE CASCADE,
                PRIMARY KEY (set_id, symbol_id)
            ) WITHOUT ROWID;
            CREATE INDEX idx_candidate_set_members_symbol ON candidate_set_members(symbol_id);
            CREATE TABLE relation_candidate_sets (
                relation_id INTEGER PRIMARY KEY REFERENCES relations(id) ON DELETE CASCADE,
                set_id      INTEGER NOT NULL REFERENCES candidate_sets(id) ON DELETE CASCADE
            );
            CREATE INDEX idx_relation_candidate_sets_set ON relation_candidate_sets(set_id);
            CREATE VIEW relation_candidates AS
                SELECT rs.relation_id AS relation_id, m.symbol_id AS symbol_id
                FROM relation_candidate_sets rs
                JOIN candidate_set_members m ON m.set_id = rs.set_id;
            CREATE TABLE relation_candidates_state (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            "#
        )),
        // 43: C and C++ files rejected for annotation or loop macros can now
        // parse. Forgetting the failed hash makes a plain reindex retry them.
        M::up(
            "UPDATE index_issues SET content_hash = NULL WHERE issue_kind = 'syntax_error'
             AND (relative_path GLOB '*.[chm]' OR relative_path GLOB '*.cpp'
                  OR relative_path GLOB '*.cc' OR relative_path GLOB '*.cxx'
                  OR relative_path GLOB '*.hpp' OR relative_path GLOB '*.hh'
                  OR relative_path GLOB '*.mm');",
        ),
        // 44: the Dart parser records calls with type arguments, type
        // references and named constructors as members of their type.
        // Forgetting the hash makes a plain reindex parse the files again.
        M::up("UPDATE files SET content_hash = '' WHERE language = 'dart';"),
        // 45: each file knows the project it belongs to, for a language whose
        // parser names a project marker (`RootedPaths`: Godot's
        // `project.godot`); NULL otherwise. Two projects in one repository no
        // longer offer each other's symbols by name. The next reindex fills
        // the column. GDScript files are parsed again, failed ones included,
        // for `uid://` links and syntax the parser now accepts.
        M::up(concat!(
            r#"
            ALTER TABLE files ADD COLUMN project TEXT;
            UPDATE files SET content_hash = '' WHERE language = 'gdscript';
            UPDATE index_issues SET content_hash = NULL
                WHERE issue_kind = 'syntax_error' AND relative_path GLOB '*.gd';
            DROP VIEW relation_candidates_view;
            "#,
            candidates_view_38_head!(
                "pt.file_id",
                "CREATE VIEW relation_candidates_view AS",
                same_name_symbols!(),
                ancestor_names!(same_project!("tf"), same_project!("ownf")),
                same_project!("ownf")
            ),
            project_scope_predicate!(),
            fixture_role_predicate!(),
            local_scope_predicate!(),
            candidates_view_33_tail!(),
            shadowed_module_predicate!(),
            ";",
        )),
        // 46: the HTML parser records the classes of elements without an `id`
        // and the calls and imports of inline scripts, and reads files with
        // template tags it used to reject. Forgetting the hashes makes a
        // plain reindex parse them again, the rejected ones included.
        M::up(
            "UPDATE files SET content_hash = '' WHERE language = 'html';
             UPDATE index_issues SET content_hash = NULL WHERE issue_kind = 'syntax_error'
             AND (relative_path LIKE '%.html' OR relative_path LIKE '%.htm');",
        ),
        // 47: the Java parser states the package of the types it names,
        // records types used only as a qualifier, in a pattern or in a bound,
        // and reads files with syntax it used to reject. Forgetting the
        // hashes makes a plain reindex parse them again.
        M::up(
            "UPDATE files SET content_hash = '' WHERE language = 'java';
             UPDATE index_issues SET content_hash = NULL WHERE issue_kind = 'syntax_error'
             AND relative_path LIKE '%.java';",
        ),
        // 48: the JS/TS parser states the whole path of a relative import,
        // binds `require` as an import, and records functions assigned to
        // members and the callbacks of `test()` and `it()`. Forgetting the
        // hashes makes a plain reindex parse the files again (ADR-060).
        M::up("UPDATE files SET content_hash = '' WHERE language = 'javascript_typescript';"),
        // 49: the Kotlin parser keeps the members of delegating classes,
        // records hidden calls and names used as values, and reads files
        // with syntax it used to reject. Forgetting the hashes makes a plain
        // reindex parse them again (ADR-061).
        M::up(
            "UPDATE files SET content_hash = '' WHERE language = 'kotlin';
             UPDATE index_issues SET content_hash = NULL WHERE issue_kind = 'syntax_error'
             AND (relative_path LIKE '%.kt' OR relative_path LIKE '%.kts');",
        ),
        // 50: the Lua parser ties calls to the binding in scope and records
        // functions used by name. Forgetting the hashes makes a plain reindex
        // parse the files again (ADR-062).
        M::up("UPDATE files SET content_hash = '' WHERE language = 'lua';"),
        // 51: the Markdown parser records standard links to notes and
        // headings and reads files it used to reject. Forgetting the hashes
        // makes a plain reindex parse them again (ADR-063).
        M::up(
            "UPDATE files SET content_hash = '' WHERE language = 'markdown';
             UPDATE index_issues SET content_hash = NULL WHERE issue_kind = 'syntax_error'
             AND relative_path LIKE '%.md';",
        ),
        // 52: the Objective-C parser reads headers, which the C++ parser
        // rejected or took for its own, and records more uses, some of them
        // through the C walker. Forgetting the hashes makes a plain reindex parse them again (ADR-064).
        // Relations are looked up by kind alone only for imports and
        // inheritance, a small part of the rows, so the index holds no others.
        // SQLite uses it only for a condition written like one side of the `OR`.
        M::up(
            "UPDATE files SET content_hash = '' WHERE language IN ('objc', 'c')
             OR (language = 'cpp' AND relative_path LIKE '%.h');
             UPDATE index_issues SET content_hash = NULL WHERE issue_kind = 'syntax_error'
             AND (relative_path LIKE '%.m' OR relative_path LIKE '%.h');
             DROP INDEX idx_relations_kind;
             CREATE INDEX idx_relations_kind ON relations(kind)
             WHERE kind = 'imports' OR kind IN ('extends', 'implements');",
        ),
        // 53: the PHP parser qualifies calls on typed properties and records
        // the uses of constants, enum cases and static properties. Forgetting
        // the hashes makes a plain reindex parse the files again (ADR-065).
        M::up("UPDATE files SET content_hash = '' WHERE language = 'php';"),
        // 54: the CSS parser reads files it used to reject and records more
        // selectors and custom properties. Forgetting the hashes makes a
        // plain reindex parse them again (ADR-066).
        M::up(
            "UPDATE files SET content_hash = '' WHERE language = 'css';
             UPDATE index_issues SET content_hash = NULL WHERE issue_kind = 'syntax_error'
             AND relative_path LIKE '%.css';",
        ),
        // 55: the JS/TS parser reads files it used to reject and records
        // ambient declarations and namespace variables. Forgetting the hashes
        // makes a plain reindex parse them again (ADR-067).
        M::up(
            "UPDATE files SET content_hash = '' WHERE language = 'javascript_typescript';
             UPDATE index_issues SET content_hash = NULL WHERE issue_kind = 'syntax_error'
             AND (relative_path LIKE '%.js' OR relative_path LIKE '%.jsx'
                  OR relative_path LIKE '%.mjs' OR relative_path LIKE '%.cjs'
                  OR relative_path LIKE '%.ts' OR relative_path LIKE '%.mts'
                  OR relative_path LIKE '%.cts' OR relative_path LIKE '%.tsx'
                  OR relative_path LIKE '%.astro' OR relative_path LIKE '%.vue');",
        ),
        // 56: the PowerShell parser reads files it used to reject and names
        // `${Name}` without its braces. Forgetting the hashes makes a plain
        // reindex parse them again (ADR-068).
        M::up(
            "UPDATE files SET content_hash = '' WHERE language = 'powershell';
             UPDATE index_issues SET content_hash = NULL WHERE issue_kind = 'syntax_error'
             AND (relative_path LIKE '%.ps1' OR relative_path LIKE '%.psm1');",
        ),
        // 57: the Python parser resolves bare names by lexical scope and
        // records more uses, bases and variables. Forgetting the hashes makes
        // a plain reindex parse Python files again (ADR-069). It accepts no
        // file it used to reject, so syntax errors keep theirs.
        M::up("UPDATE files SET content_hash = '' WHERE language = 'python';"),
        // 58: the same for R, whose parser records calls, uses, classes and
        // evidence it used to miss, and no `:=` variable (ADR-070).
        M::up("UPDATE files SET content_hash = '' WHERE language = 'r';"),
        // 59: the same for Ruby, whose parser records the calls, constant uses,
        // aliases, members and evidence it used to miss (ADR-071).
        M::up("UPDATE files SET content_hash = '' WHERE language = 'ruby';"),
        // 60: the same for Rust, whose parser records constant, bound and
        // imported value uses, and reads files it used to reject (ADR-072).
        M::up(
            "UPDATE files SET content_hash = '' WHERE language = 'rust';
             UPDATE index_issues SET content_hash = NULL WHERE issue_kind = 'syntax_error'
             AND relative_path LIKE '%.rs';",
        ),
        // 61: the same for Solidity, whose parser records uses of types, state
        // variables and constants, and calls with options (ADR-073). It
        // accepts no file it used to reject, so syntax errors keep theirs.
        M::up("UPDATE files SET content_hash = '' WHERE language = 'solidity';"),
    ])
}

/// The statement that stores the candidates of the representative relations
/// in `temp.cand_rep` (one per group of relations the view cannot tell apart): the
/// `relation_candidates_view` of migration 45 with the lookups it repeats per
/// candidate read from temporary tables the refresh fills once ([`crate::candidates`]). `INSERT` is the only change to
/// the view's rules; the oracle test compares the two.
pub(crate) const STORE_CANDIDATES_SQL: &str = concat!(
    candidates_view_38_head!(
        "pt.file_id",
        "INSERT OR IGNORE INTO temp.cand_rc (relation_id, symbol_id)",
        qualified_same_name_symbols!(),
        stored_ancestor_names!(),
        same_project!("ownf")
    ),
    project_scope_predicate!(),
    fixture_role_predicate!(),
    // `local_scope_predicate`, read from what the refresh grouped per file: a
    // minified bundle holds thousands of functions of one name, and the
    // predicate reads them all for each candidate.
    "                  AND (s.kind <> 'variable'
                       OR s.parent IS NULL
                       OR NOT EXISTS (SELECT 1 FROM temp.cand_callers p
                                      WHERE p.file_id = s.file_id AND p.name = s.parent)
                       OR (sf.id = cf.id
                           AND EXISTS (SELECT 1 FROM temp.cand_ranges p
                                       WHERE p.file_id = s.file_id AND p.name = s.parent
                                         AND p.line <= r.line AND p.end_line >= r.line)))
",
    candidates_view_33_tail!(
        "EXISTS (SELECT 1 FROM temp.cand_mod cm
                 WHERE cm.file_id = s.file_id AND cm.name = r.target_module)",
        "EXISTS (SELECT 1 FROM temp.cand_mod_types mt
                 WHERE mt.q = r.qualifier AND mt.module = r.target_module)",
        "NOT EXISTS (SELECT 1 FROM temp.cand_callers p
                                   WHERE p.file_id = s.file_id AND p.name = s.parent)",
        "NOT EXISTS (SELECT 1 FROM temp.cand_nested n WHERE n.id = s.id)"
    ),
    shadowed_module_predicate!(),
    "\n AND r.id IN (SELECT rep FROM temp.cand_rep)"
);

/// Fills `temp.ts_alias_candidates` with the view's rows for the relations the
/// refresh evaluates. In `temp` it hides the view of the same name from
/// [`STORE_CANDIDATES_SQL`], which asks for them once per relation and once per
/// candidate.
pub(crate) const STORE_TS_ALIASES_SQL: &str = concat!(
    "CREATE TEMP TABLE ts_alias_candidates (relation_id INTEGER, symbol_id INTEGER);
     INSERT INTO temp.ts_alias_candidates
     ",
    ts_alias_select!(
        "+sf.language",
        "+s.kind",
        " AND r.id IN (SELECT rep FROM temp.cand_rep)"
    ),
    ";
     CREATE INDEX temp.ts_alias_candidates_key
         ON ts_alias_candidates(relation_id, symbol_id);"
);

#[cfg(test)]
mod module_shadow_tests;

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::migrations;

    #[test]
    fn path_catalog_migration_adds_an_empty_catalog_beside_existing_files(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 35)?;
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
             VALUES (1, 'src/main.go', 'go', 'abc', 0);",
        )?;
        migrations().to_latest(&mut conn)?;
        let (files, catalog): (i64, i64) = conn.query_row(
            "SELECT (SELECT COUNT(*) FROM files), (SELECT COUNT(*) FROM path_catalog)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        assert_eq!((files, catalog), (1, 0));
        let hash: String =
            conn.query_row("SELECT content_hash FROM files WHERE id = 1", [], |row| {
                row.get(0)
            })?;
        assert_eq!(hash, "abc", "the catalog must not force a reparse");
        conn.execute(
            "INSERT INTO path_catalog (relative_path, category, format, evidence, modified_ns, rules)
             VALUES ('docs/a.pdf', 'document', 'pdf', 'extension', 0, 'v1')",
            [],
        )?;
        Ok(())
    }

    #[test]
    fn path_pinned_alias_migration_offers_an_alias_in_the_pinned_file_only(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 32)?;
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'hero.gd', 'gdscript', 'h1', 0),
                 (2, 'other/hero.gd', 'gdscript', 'h2', 0),
                 (3, 'level.tscn', 'gdscript', 'h3', 0);
             INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len) VALUES
                 (1, 1, 'Hero', 'class', 'hero.gd', 1, 1, 1),
                 (2, 2, 'Rival', 'class', 'hero.gd', 1, 1, 1),
                 (3, 3, 'level.tscn', 'module', NULL, 1, 1, 1);
             INSERT INTO symbol_aliases (symbol_id, alias) VALUES (1, 'hero'), (2, 'hero');
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed, target_kind, target_path) VALUES
                 (1, 3, 'references', 'hero', 1, 1, 1, 1, 'class', 'hero.gd'),
                 (2, 3, 'references', 'hero', 2, 1, 1, 1, 'class', NULL);",
        )?;
        let candidates = |conn: &Connection, relation: i64| -> rusqlite::Result<Vec<i64>> {
            conn.prepare("SELECT symbol_id FROM relation_candidates WHERE relation_id = ?1")?
                .query_map([relation], |r| r.get(0))?
                .collect()
        };
        let empty: [i64; 0] = [];
        assert_eq!(
            candidates(&conn, 1)?,
            empty,
            "before, aliases fed modules only"
        );
        migrations().to_version(&mut conn, 33)?;
        assert_eq!(candidates(&conn, 1)?, [1], "the pinned file's alias");
        assert_eq!(
            candidates(&conn, 2)?,
            empty,
            "an unpinned class name is not an alias"
        );
        let hashes: Vec<String> = conn
            .prepare("SELECT content_hash FROM files ORDER BY id")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        assert_eq!(hashes, ["", "", ""], "GDScript files are reparsed");
        Ok(())
    }

    #[test]
    fn join_point_migration_queues_existing_files_for_reparse(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 19)?;
        conn.execute(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('api.rs', 'rust', 'old-hash', 0)",
            [],
        )?;
        migrations().to_latest(&mut conn)?;
        let hash: String = conn.query_row("SELECT content_hash FROM files", [], |r| r.get(0))?;
        let points: u32 = conn.query_row("SELECT COUNT(*) FROM join_points", [], |r| r.get(0))?;
        assert!(hash.is_empty());
        assert_eq!(points, 0);
        Ok(())
    }

    #[test]
    fn alias_migration_reparses_without_inventing_legacy_aliases(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 10)?;
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 VALUES (1, 'Other.md', 'markdown', 'old-hash', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 VALUES (1, 1, 'Other', 'module', 1, 1, 1), (2, 1, 'Alpha', 'element', 2, 1, 1);
             INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len)
                 VALUES (1, 'references', 'alias:Alpha', 1, 1, 0),
                        (1, 'references', 'Alpha', 3, 1, 1);",
        )?;
        migrations().to_latest(&mut conn)?;
        let aliases: i64 =
            conn.query_row("SELECT COUNT(*) FROM symbol_aliases", [], |r| r.get(0))?;
        let candidates: i64 =
            conn.query_row("SELECT COUNT(*) FROM relation_candidates", [], |r| r.get(0))?;
        assert_eq!(aliases, 0);
        assert_eq!(candidates, 0);
        let hash: String = conn.query_row("SELECT content_hash FROM files", [], |r| r.get(0))?;
        assert_eq!(hash, "");
        conn.execute("UPDATE files SET content_hash = 'reparsed'", [])?;
        migrations().to_latest(&mut conn)?;
        let hash: String = conn.query_row("SELECT content_hash FROM files", [], |r| r.get(0))?;
        assert_eq!(hash, "reparsed", "hash invalidation runs only once");
        Ok(())
    }

    /// The literals migration forces a full re-parse of an existing index.
    #[test]
    fn literals_migration_invalidates_every_content_hash() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        let before_literals = 7;
        migrations().to_version(&mut conn, before_literals)?;
        conn.execute(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('src/lib.rs', 'rust', 'abc123', 0)",
            [],
        )?;
        migrations().to_latest(&mut conn)?;
        let hash: String = conn.query_row("SELECT content_hash FROM files", [], |r| r.get(0))?;
        assert_eq!(hash, "");
        Ok(())
    }

    /// Declaration details (ADR-034): migrating an index that already holds
    /// data keeps every row, creates both empty tables and forces one reparse
    /// so parsers can record details.
    #[test]
    fn symbol_details_migration_keeps_rows_and_forces_one_reparse(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 15)?;
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 VALUES (1, 'src/lib.rs', 'rust', 'abc123', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 VALUES (1, 1, 'run', 'function', 1, 1, 1);",
        )?;
        migrations().to_latest(&mut conn)?;
        let count = |sql: &str| -> rusqlite::Result<i64> { conn.query_row(sql, [], |r| r.get(0)) };
        assert_eq!(count("SELECT COUNT(*) FROM symbols")?, 1);
        assert_eq!(count("SELECT COUNT(*) FROM symbol_details")?, 0);
        assert_eq!(count("SELECT COUNT(*) FROM symbol_parameters")?, 0);
        let hash: String = conn.query_row("SELECT content_hash FROM files", [], |r| r.get(0))?;
        assert_eq!(hash, "");
        Ok(())
    }

    fn assert_legacy_migration(
        version: usize,
        seed: &str,
        expected_candidates: i64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, version)?;
        conn.execute_batch(seed)?;
        migrations().to_latest(&mut conn)?;
        let candidates: i64 =
            conn.query_row("SELECT COUNT(*) FROM relation_candidates_view", [], |r| {
                r.get(0)
            })?;
        assert_eq!(candidates, expected_candidates);
        let hash: String = conn.query_row("SELECT content_hash FROM files", [], |r| r.get(0))?;
        assert_eq!(hash, "");
        Ok(())
    }

    /// A relation written before resolution existed is never resolved by
    /// name after the migration — not even to the only same-named symbol —
    /// and its file is queued for the reparse that records real evidence.
    #[test]
    fn resolution_migration_leaves_legacy_relations_unresolved(
    ) -> Result<(), Box<dyn std::error::Error>> {
        assert_legacy_migration(
            8,
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 VALUES (1, 'src/lib.rs', 'rust', 'abc123', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 VALUES (1, 1, 'main', 'function', 1, 1, 1), (2, 1, 'helper', 'function', 2, 1, 1);
             INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len)
                 VALUES (1, 'calls', 'helper', 1, 1, 1);",
            0,
        )
    }

    /// Migration 15 (ADR-035): a variable declared inside a function is a
    /// candidate only for a relation from its own file. A file-level
    /// variable, a global first assigned in a function (no parent) and a
    /// variable under a same-named container stay candidates from anywhere;
    /// a same-named variable is no container. Applied to an index that already holds the data, with no
    /// reparse: the view reads only columns the index already has.
    #[test]
    fn function_local_variable_migration_scopes_candidates_to_their_file(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 14)?;
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'lua/physics.lua', 'lua', 'h1', 0),
                 (2, 'lua/hud.lua', 'lua', 'h2', 0);
             INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len) VALUES
                 (1, 1, 'step', 'function', NULL, 1, 1, 1),
                 (2, 1, 'speed', 'variable', 'step', 2, 1, 1),
                 (3, 1, 'gravity', 'variable', NULL, 3, 1, 1),
                 (4, 1, 'Body', 'class', NULL, 4, 1, 1),
                 (5, 1, 'Body', 'function', NULL, 5, 1, 1),
                 (6, 1, 'mass', 'variable', 'Body', 6, 1, 1),
                 (7, 2, 'draw', 'function', NULL, 1, 1, 1),
                 (8, 1, 'remaining', 'function', NULL, 7, 1, 1),
                 (9, 1, 'now', 'variable', 'remaining', 8, 1, 1),
                 (10, 1, 'remaining', 'variable', 'step', 9, 1, 1);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed) VALUES
                 (1, 7, 'calls', 'speed', 4, 1, 1, 1),
                 (2, 1, 'references', 'speed', 3, 1, 1, 1),
                 (3, 7, 'references', 'gravity', 5, 1, 1, 1),
                 (4, 7, 'references', 'mass', 6, 1, 1, 1),
                 (5, 7, 'calls', 'now', 7, 1, 1, 1);",
        )?;
        migrations().to_version(&mut conn, 15)?;
        let candidates = |relation: i64| -> rusqlite::Result<i64> {
            conn.query_row(
                "SELECT COUNT(*) FROM relation_candidates WHERE relation_id = ?1",
                [relation],
                |r| r.get(0),
            )
        };
        assert_eq!(candidates(1)?, 0, "another file's function-local `speed`");
        assert_eq!(candidates(2)?, 1, "the same file's `speed`");
        assert_eq!(candidates(3)?, 1, "a file-level variable");
        assert_eq!(candidates(4)?, 1, "a parent that is not only a function");
        assert_eq!(
            candidates(5)?,
            0,
            "a same-named variable can't be the parent of `now`"
        );
        let hash: String =
            conn.query_row("SELECT content_hash FROM files WHERE id = 1", [], |r| {
                r.get(0)
            })?;
        assert_eq!(hash, "h1", "no reparse needed");
        Ok(())
    }

    /// ADR-036: an existing row keeps its field candidate and every file is
    /// queued for reparse; a row with `not_field` keeps every other kind.
    #[test]
    fn not_field_migration_rules_out_only_fields() -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 16)?;
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'shop/page.py', 'python', 'h1', 0),
                 (2, 'shop/report.py', 'python', 'h2', 0);
             INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len) VALUES
                 (1, 1, 'Page', 'class', NULL, 1, 1, 1),
                 (2, 1, 'items', 'field', 'Page', 2, 1, 1),
                 (3, 1, 'Cart', 'class', NULL, 3, 1, 1),
                 (4, 1, 'items', 'method', 'Cart', 4, 1, 1),
                 (5, 2, 'report', 'function', NULL, 1, 1, 1);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed) VALUES
                 (1, 5, 'calls', 'items', 2, 1, 1, 1);",
        )?;
        migrations().to_version(&mut conn, 17)?;
        let candidates = |conn: &Connection| -> rusqlite::Result<Vec<i64>> {
            let mut stmt = conn.prepare(
                "SELECT symbol_id FROM relation_candidates WHERE relation_id = 1 ORDER BY 1",
            )?;
            let ids = stmt.query_map([], |r| r.get(0))?.collect();
            ids
        };
        assert_eq!(candidates(&conn)?, [2, 4], "an existing row is unchanged");
        let hash: String =
            conn.query_row("SELECT content_hash FROM files WHERE id = 1", [], |r| {
                r.get(0)
            })?;
        assert_eq!(hash, "", "every file is reparsed");
        conn.execute("UPDATE relations SET not_field = 1 WHERE id = 1", [])?;
        assert_eq!(
            candidates(&conn)?,
            [4],
            "the field is ruled out, the method kept"
        );
        Ok(())
    }

    /// The note-graph migration keeps every existing relation's candidates
    /// (the new constraints are NULL there) and queues a reparse so notes get
    /// their module symbols and path-aware targets.
    #[test]
    fn note_graph_migration_invalidates_hashes_and_constrains_nothing_retroactively(
    ) -> Result<(), Box<dyn std::error::Error>> {
        assert_legacy_migration(
            9,
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at)
                 VALUES (1, 'a.md', 'markdown', 'abc123', 0);
             INSERT INTO symbols (id, file_id, name, kind, line, column, byte_len)
                 VALUES (1, 1, 'A', 'element', 1, 1, 1), (2, 1, 'B', 'element', 2, 1, 1);
             INSERT INTO relations (from_symbol_id, kind, to_name, line, column, byte_len, targets_parsed)
                 VALUES (1, 'references', 'B', 1, 1, 1, 1);",
            1,
        )
    }

    /// Migration 18 (ADR-037): a type-qualified relation also reaches a
    /// method of an ancestor the index records for that type, unless the
    /// type or a nearer ancestor declares a member of that name. Applied to an index
    /// that already holds the data, with no reparse.
    #[test]
    fn inherited_member_migration_reaches_only_a_recorded_ancestor(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 17)?;
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'Repo.cs', 'csharp', 'h1', 0),
                 (2, 'Repo.java', 'java', 'h2', 0);
             INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len) VALUES
                 (1, 1, 'Base', 'class', NULL, 1, 1, 1),
                 (2, 1, 'Save', 'method', 'Base', 2, 1, 1),
                 (3, 1, 'Find', 'method', 'Base', 3, 1, 1),
                 (4, 1, 'Child', 'class', NULL, 4, 1, 1),
                 (5, 1, 'Find', 'method', 'Child', 5, 1, 1),
                 (6, 1, 'Old', 'method', 'Grand', 6, 1, 1),
                 (7, 2, 'Other', 'class', NULL, 1, 1, 1);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed, qualifier) VALUES
                 (1, 4, 'extends', 'Base', 4, 1, 1, 1, NULL),
                 (2, 7, 'extends', 'Base', 1, 1, 1, 1, NULL),
                 (3, 5, 'calls', 'Save', 5, 1, 1, 1, 'Child'),
                 (4, 5, 'calls', 'Find', 5, 1, 1, 1, 'Child'),
                 (5, 5, 'calls', 'Old', 5, 1, 1, 1, 'Child'),
                 (6, 7, 'calls', 'Save', 1, 1, 1, 1, 'Other');",
        )?;
        let candidates = |conn: &Connection, relation: i64| -> rusqlite::Result<Vec<i64>> {
            let mut stmt = conn.prepare(
                "SELECT symbol_id FROM relation_candidates WHERE relation_id = ?1
                 ORDER BY symbol_id",
            )?;
            let ids = stmt
                .query_map([relation], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<i64>>>();
            ids
        };
        assert!(candidates(&conn, 3)?.is_empty(), "before: no candidate");
        migrations().to_version(&mut conn, 18)?;
        assert_eq!(candidates(&conn, 3)?, [2], "Base's Save, inherited");
        assert_eq!(
            candidates(&conn, 4)?,
            [5],
            "Child's own Find shadows Base's"
        );
        assert!(
            candidates(&conn, 5)?.is_empty(),
            "Grand is no recorded ancestor"
        );
        assert!(
            candidates(&conn, 6)?.is_empty(),
            "a Java type's supertype is no C# method's"
        );
        let hash: String =
            conn.query_row("SELECT content_hash FROM files WHERE id = 1", [], |r| {
                r.get(0)
            })?;
        assert_eq!(hash, "h1", "no reparse needed");
        Ok(())
    }

    /// Migration 22 (issue #388): in C# and C++ a supertype relation names a
    /// type, so a constructor or function spelled like the class is no
    /// candidate. Other languages keep non-type candidates: a JS class may
    /// extend a constructor function, a Python class a variable holding one.
    #[test]
    fn file_scoped_migration_offers_a_symbol_only_to_its_own_file(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 24)?;
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'Aliases.cs', 'csharp', 'h1', 0),
                 (2, 'Program.cs', 'csharp', 'h2', 0);
             INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len) VALUES
                 (1, 1, 'Money', 'type_alias', NULL, 1, 1, 1),
                 (2, 1, 'Ledger', 'class', NULL, 2, 1, 1),
                 (3, 2, 'Run', 'method', NULL, 1, 1, 1);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed) VALUES
                 (1, 3, 'calls', 'Money', 1, 1, 1, 1),
                 (2, 2, 'references', 'Money', 2, 1, 1, 1);",
        )?;
        let candidates = |conn: &Connection, relation: i64| -> rusqlite::Result<Vec<i64>> {
            conn.prepare("SELECT symbol_id FROM relation_candidates WHERE relation_id = ?1")?
                .query_map([relation], |r| r.get(0))?
                .collect()
        };
        migrations().to_version(&mut conn, 25)?;
        assert_eq!(
            candidates(&conn, 1)?,
            [1],
            "an existing row is not file-scoped"
        );
        conn.execute("UPDATE symbols SET file_scoped = 1 WHERE id = 1", [])?;
        let empty: [i64; 0] = [];
        assert_eq!(candidates(&conn, 1)?, empty, "another file never names it");
        assert_eq!(candidates(&conn, 2)?, [1], "its own file does");
        let hash: String =
            conn.query_row("SELECT content_hash FROM files WHERE id = 1", [], |r| {
                r.get(0)
            })?;
        assert_eq!(hash, "", "every file is reparsed");
        Ok(())
    }

    #[test]
    fn top_level_migration_drops_type_members_of_bare_names(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 23)?;
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'models.ts', 'javascript_typescript', 'h1', 0),
                 (2, 'app.ts', 'javascript_typescript', 'h2', 0);
             INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len) VALUES
                 (1, 1, 'format', 'method', 'Money', 1, 1, 1),
                 (2, 1, 'format', 'field', 'Bridge', 2, 1, 1),
                 (3, 1, 'format', 'function', NULL, 3, 1, 1),
                 (4, 2, 'main', 'function', NULL, 1, 1, 1);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed) VALUES
                 (1, 4, 'calls', 'format', 2, 1, 1, 1),
                 (2, 4, 'calls', 'format', 3, 1, 1, 1);",
        )?;
        let candidates = |conn: &Connection, relation: i64| -> rusqlite::Result<Vec<i64>> {
            conn.prepare(
                "SELECT symbol_id FROM relation_candidates WHERE relation_id = ?1
                 ORDER BY symbol_id",
            )?
            .query_map([relation], |r| r.get(0))?
            .collect()
        };
        migrations().to_version(&mut conn, 24)?;
        assert_eq!(
            candidates(&conn, 1)?,
            [1, 2, 3],
            "an existing row keeps them"
        );
        conn.execute("UPDATE relations SET top_level = 1 WHERE id = 1", [])?;
        assert_eq!(candidates(&conn, 1)?, [3], "a bare name: the function only");
        assert_eq!(
            candidates(&conn, 2)?,
            [1, 2, 3],
            "a member access keeps members"
        );
        let hash: String =
            conn.query_row("SELECT content_hash FROM files WHERE id = 1", [], |r| {
                r.get(0)
            })?;
        assert_eq!(hash, "", "every file is reparsed");
        Ok(())
    }

    #[test]
    fn nested_function_migration_scopes_candidates_to_their_file(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 22)?;
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'lib.js', 'javascript', 'h1', 0),
                 (2, 'bundle.js', 'javascript', 'h2', 0),
                 (3, 'app.js', 'javascript', 'h3', 0);
             INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len,
                                  end_line) VALUES
                 (1, 1, 'outer', 'function', NULL, 1, 1, 100, 10),
                 (2, 1, 'inner', 'function', NULL, 2, 3, 10, 3),
                 (3, 1, 'top', 'function', NULL, 12, 1, 30, 14),
                 (4, 1, 'last', 'function', NULL, 20, 1, 40, 25),
                 (5, 1, 'tail', 'function', NULL, 24, 3, 9, 25),
                 (6, 1, 'legacy', 'function', NULL, 5, 3, 9, NULL),
                 (7, 2, 'wrap', 'function', NULL, 1, 1, 500, 1),
                 (8, 2, 'em', 'function', NULL, 1, 50, 20, 1),
                 (9, 2, 'a', 'function', NULL, 1, 600, 10, 1),
                 (10, 2, 'b', 'function', NULL, 1, 620, 10, 1),
                 (11, 3, 'main', 'function', NULL, 1, 1, 50, 9);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed) VALUES
                 (1, 11, 'calls', 'inner', 2, 1, 1, 1),
                 (2, 11, 'calls', 'em', 3, 1, 1, 1),
                 (3, 11, 'calls', 'a', 4, 1, 1, 1),
                 (4, 11, 'calls', 'b', 5, 1, 1, 1),
                 (5, 11, 'calls', 'top', 6, 1, 1, 1),
                 (6, 11, 'calls', 'tail', 7, 1, 1, 1),
                 (7, 11, 'calls', 'legacy', 8, 1, 1, 1),
                 (8, 1, 'calls', 'inner', 4, 3, 1, 1);",
        )?;
        let candidates = |conn: &Connection, relation: i64| -> rusqlite::Result<Vec<i64>> {
            conn.prepare("SELECT symbol_id FROM relation_candidates WHERE relation_id = ?1")?
                .query_map([relation], |r| r.get(0))?
                .collect()
        };
        assert_eq!(
            candidates(&conn, 1)?,
            [2],
            "before: a nested function is offered"
        );
        migrations().to_version(&mut conn, 23)?;
        let empty: [i64; 0] = [];
        assert_eq!(candidates(&conn, 1)?, empty, "nested, from another file");
        assert_eq!(candidates(&conn, 2)?, empty, "nested on one minified line");
        assert_eq!(candidates(&conn, 3)?, [9], "a one-line sibling stays");
        assert_eq!(candidates(&conn, 4)?, [10], "a one-line sibling stays");
        assert_eq!(candidates(&conn, 5)?, [3], "a top-level function stays");
        assert_eq!(candidates(&conn, 6)?, [5], "same end line: ambiguous, kept");
        assert_eq!(candidates(&conn, 7)?, [6], "no end line: kept");
        assert_eq!(candidates(&conn, 8)?, [2], "its own file keeps it");
        let hash: String =
            conn.query_row("SELECT content_hash FROM files WHERE id = 1", [], |r| {
                r.get(0)
            })?;
        assert_eq!(hash, "h1", "no reparse needed");
        Ok(())
    }

    #[test]
    fn supertype_migration_drops_non_type_candidates_in_csharp_and_cpp(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 21)?;
        conn.execute_batch(
            "INSERT INTO files (id, relative_path, language, content_hash, last_indexed_at) VALUES
                 (1, 'Repo.cs', 'csharp', 'h1', 0),
                 (2, 'widget.cpp', 'cpp', 'h2', 0),
                 (3, 'base.js', 'javascript', 'h3', 0);
             INSERT INTO symbols (id, file_id, name, kind, parent, line, column, byte_len) VALUES
                 (1, 1, 'Repo', 'class', NULL, 1, 1, 1),
                 (2, 1, 'Repo', 'method', 'Repo', 2, 1, 1),
                 (3, 1, 'Stock', 'class', NULL, 3, 1, 1),
                 (4, 1, 'Stock', 'method', 'Stock', 4, 1, 1),
                 (5, 2, 'Widget', 'class', NULL, 1, 1, 1),
                 (6, 2, 'Widget', 'method', 'Widget', 2, 1, 1),
                 (7, 2, 'Button', 'class', NULL, 3, 1, 1),
                 (8, 3, 'Base', 'function', NULL, 1, 1, 1),
                 (9, 3, 'Child', 'class', NULL, 2, 1, 1);
             INSERT INTO relations (id, from_symbol_id, kind, to_name, line, column, byte_len,
                                    targets_parsed) VALUES
                 (1, 3, 'extends', 'Repo', 3, 1, 1, 1),
                 (2, 7, 'extends', 'Widget', 3, 1, 1, 1),
                 (3, 9, 'extends', 'Base', 2, 1, 1, 1),
                 (4, 4, 'calls', 'Repo', 4, 1, 1, 1);",
        )?;
        let candidates = |conn: &Connection, relation: i64| -> rusqlite::Result<Vec<i64>> {
            let mut stmt = conn.prepare(
                "SELECT symbol_id FROM relation_candidates WHERE relation_id = ?1
                 ORDER BY symbol_id",
            )?;
            let ids = stmt
                .query_map([relation], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<i64>>>();
            ids
        };
        assert_eq!(
            candidates(&conn, 1)?,
            [1, 2],
            "before: class and constructor"
        );
        migrations().to_version(&mut conn, 22)?;
        assert_eq!(candidates(&conn, 1)?, [1], "C#: the class only");
        assert_eq!(candidates(&conn, 2)?, [5], "C++: the class only");
        assert_eq!(
            candidates(&conn, 3)?,
            [8],
            "JS: a constructor function stays"
        );
        assert_eq!(
            candidates(&conn, 4)?,
            [1, 2],
            "a call keeps the constructor"
        );
        let hash: String =
            conn.query_row("SELECT content_hash FROM files WHERE id = 1", [], |r| {
                r.get(0)
            })?;
        assert_eq!(hash, "h1", "no reparse needed");
        Ok(())
    }

    #[test]
    fn c_macro_migration_retries_rejected_c_and_cpp_files_only(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 42)?;
        conn.execute_batch(
            "INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('a.c', 'syntax_error', 'x', 0, 'h'),
                    ('a.h', 'syntax_error', 'x', 0, 'h'),
                    ('a.py', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 43)?;
        let kept: String = conn.query_row(
            "SELECT group_concat(relative_path) FROM index_issues WHERE content_hash IS NOT NULL",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.py");
        Ok(())
    }

    #[test]
    fn dart_migration_reparses_dart_files_only() -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 43)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.dart', 'dart', 'h', 0), ('a.py', 'python', 'h', 0);",
        )?;
        migrations().to_version(&mut conn, 44)?;
        let reset: String = conn.query_row(
            "SELECT group_concat(relative_path) FROM files WHERE content_hash = ''",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(reset, "a.dart");
        Ok(())
    }

    #[test]
    fn html_migration_reparses_html_files_and_retries_rejected_ones(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 45)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.html', 'html', 'h', 0), ('a.css', 'css', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.html', 'syntax_error', 'x', 0, 'h'),
                    ('b.HTM', 'syntax_error', 'x', 0, 'h'),
                    ('b.css', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 46)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.css b.css");
        Ok(())
    }

    #[test]
    fn java_migration_reparses_java_files_and_retries_rejected_ones(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 46)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.java', 'java', 'h', 0), ('a.css', 'css', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.java', 'syntax_error', 'x', 0, 'h'),
                    ('B.JAVA', 'syntax_error', 'x', 0, 'h'),
                    ('b.css', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 47)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.css b.css");
        Ok(())
    }

    #[test]
    fn js_ts_migration_reparses_only_js_ts_files() -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 47)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.ts', 'javascript_typescript', 'h', 0), ('a.css', 'css', 'h', 0);",
        )?;
        migrations().to_version(&mut conn, 48)?;
        let kept: String = conn.query_row(
            "SELECT group_concat(relative_path) FROM files WHERE content_hash <> ''",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.css");
        Ok(())
    }

    #[test]
    fn kotlin_migration_reparses_kotlin_files_and_retries_rejected_ones(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 48)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.kt', 'kotlin', 'h', 0), ('a.kts', 'kotlin', 'h', 0),
                    ('a.java', 'java', 'h', 0), ('a.css', 'css', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.kt', 'syntax_error', 'x', 0, 'h'),
                    ('b.kts', 'syntax_error', 'x', 0, 'h'),
                    ('B.KT', 'syntax_error', 'x', 0, 'h'),
                    ('b.css', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 49)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.java,a.css b.css");
        Ok(())
    }

    #[test]
    fn lua_migration_reparses_only_lua_files() -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 49)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.lua', 'lua', 'h', 0), ('a.kt', 'kotlin', 'h', 0);",
        )?;
        migrations().to_version(&mut conn, 50)?;
        let kept: String = conn.query_row(
            "SELECT group_concat(relative_path) FROM files WHERE content_hash <> ''",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.kt");
        Ok(())
    }

    #[test]
    fn php_migration_reparses_only_php_files() -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 52)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.php', 'php', 'h', 0), ('a.lua', 'lua', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.php', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 53)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.lua b.php");
        Ok(())
    }

    #[test]
    fn python_migration_reparses_only_python_files() -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 56)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.py', 'python', 'h', 0), ('a.pyi', 'python', 'h', 0),
                    ('a.ps1', 'powershell', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.py', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 57)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.ps1 b.py");
        Ok(())
    }

    #[test]
    fn r_migration_reparses_only_r_files() -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 57)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.R', 'r', 'h', 0), ('b.r', 'r', 'h', 0), ('a.py', 'python', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('c.R', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 58)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.py c.R");
        Ok(())
    }

    #[test]
    fn ruby_migration_reparses_only_ruby_files() -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 58)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.rb', 'ruby', 'h', 0), ('b.rb', 'ruby', 'h', 0), ('a.R', 'r', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('c.rb', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 59)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.R c.rb");
        Ok(())
    }

    #[test]
    fn rust_migration_reparses_rust_files_and_retries_rejected_ones(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 59)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.rs', 'rust', 'h', 0), ('a.rb', 'ruby', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.rs', 'syntax_error', 'x', 0, 'h'),
                    ('b.rb', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 60)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.rb b.rb");
        Ok(())
    }

    #[test]
    fn solidity_migration_reparses_only_solidity_files() -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 60)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.sol', 'solidity', 'h', 0), ('a.rs', 'rust', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.sol', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 61)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.rs b.sol");
        Ok(())
    }

    #[test]
    fn css_migration_reparses_css_files_and_retries_rejected_ones(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 53)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.css', 'css', 'h', 0), ('a.html', 'html', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.css', 'syntax_error', 'x', 0, 'h'),
                    ('b.php', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 54)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.html b.php");
        Ok(())
    }

    #[test]
    fn js_ts_migration_reparses_js_ts_files_and_retries_rejected_ones(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 54)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.ts', 'javascript_typescript', 'h', 0), ('a.css', 'css', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.tsx', 'syntax_error', 'x', 0, 'h'),
                    ('b.php', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 55)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.css b.php");
        Ok(())
    }

    #[test]
    fn powershell_migration_reparses_scripts_and_retries_rejected_ones(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 55)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.ps1', 'powershell', 'h', 0), ('a.sh', 'bash', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.ps1', 'syntax_error', 'x', 0, 'h'),
                    ('B.PSM1', 'syntax_error', 'x', 0, 'h'),
                    ('b.php', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 56)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.sh b.php");
        Ok(())
    }

    #[test]
    fn markdown_migration_reparses_markdown_files_and_retries_rejected_ones(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 50)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.md', 'markdown', 'h', 0), ('a.lua', 'lua', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.md', 'syntax_error', 'x', 0, 'h'),
                    ('B.MD', 'syntax_error', 'x', 0, 'h'),
                    ('b.css', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 51)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.lua b.css");
        Ok(())
    }

    #[test]
    fn objc_migration_reparses_objc_files_and_headers() -> Result<(), Box<dyn std::error::Error>> {
        let mut conn = Connection::open_in_memory()?;
        crate::search::register_functions(&conn)?;
        migrations().to_version(&mut conn, 51)?;
        conn.execute_batch(
            "INSERT INTO files (relative_path, language, content_hash, last_indexed_at)
             VALUES ('a.m', 'objc', 'h', 0), ('a.c', 'c', 'h', 0), ('a.h', 'cpp', 'h', 0), ('a.cpp', 'cpp', 'h', 0);
             INSERT INTO index_issues (relative_path, issue_kind, detail, detected_at, content_hash)
             VALUES ('b.h', 'syntax_error', 'x', 0, 'h'),
                    ('b.m', 'syntax_error', 'x', 0, 'h'),
                    ('b.css', 'syntax_error', 'x', 0, 'h');",
        )?;
        migrations().to_version(&mut conn, 52)?;
        let kept: String = conn.query_row(
            "SELECT (SELECT group_concat(relative_path) FROM files WHERE content_hash <> '')
                 || ' ' || (SELECT group_concat(relative_path) FROM index_issues
                            WHERE content_hash IS NOT NULL)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(kept, "a.cpp b.css");
        Ok(())
    }
}
