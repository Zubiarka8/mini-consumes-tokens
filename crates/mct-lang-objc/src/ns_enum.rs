//! `typedef NS_ENUM(Type, Name) { … };` (and `NS_OPTIONS`, `NS_ERROR_ENUM`,
//! or a project's own `X_ENUM(Type, Name, …)`) is a macro that
//! tree-sitter-objc cannot read: the whole file would fail to parse. Before
//! parsing, each such header is rewritten to the enum it expands to,
//! `enum Name : Type`, padded with spaces to the same byte length so every
//! position after it is unchanged.

/// `source` with every `typedef X_ENUM(T, N)` on one line rewritten, or
/// `None` when it has none.
pub(crate) fn rewrite(source: &str) -> Option<String> {
    let mut out = source.to_string();
    let mut changed = false;
    let mut from = 0;
    while let Some(at) = out[from..].find("typedef") {
        let start = from + at;
        from = start + "typedef".len();
        let rest = &out[from..];
        let gap = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        let after = &rest[gap..];
        let Some(macro_name) = after
            .split_once('(')
            .map(|(name, _)| name)
            .filter(|name| gap > 0 && is_enum_macro(name))
        else {
            continue;
        };
        // `NS_ERROR_ENUM(Domain, Name)` writes no type: it is an NSInteger.
        let error_enum = macro_name == "NS_ERROR_ENUM";
        let args_start = from + gap + macro_name.len() + 1;
        let Some(close) = out[args_start..].find(')') else {
            continue;
        };
        let args = &out[args_start..args_start + close];
        let mut parts = args.split(',').map(str::trim);
        let (Some(ty), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        let ty = if error_enum { "NSInteger" } else { ty };
        let simple = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == ' ')
        };
        if args.contains('\n') || !simple(ty) || !simple(name) || name.contains(' ') {
            continue;
        }
        let end = args_start + close + 1;
        let replacement = format!("enum {name} : {ty}");
        let padded = format!("{replacement:<width$}", width = end - start);
        out.replace_range(start..end, &padded);
        changed = true;
        from = end;
    }
    changed.then_some(out)
}

fn is_enum_macro(name: &str) -> bool {
    (name.ends_with("_ENUM") || name.ends_with("_OPTIONS"))
        && name
            .bytes()
            .all(|b| b == b'_' || b.is_ascii_uppercase() || b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::rewrite;

    #[test]
    fn rewrites_the_macro_to_an_enum_of_the_same_length() {
        let source = "typedef NS_ENUM(NSInteger, Mood) {\n    MoodHappy,\n};\n";
        let out = rewrite(source).unwrap_or_default();
        assert_eq!(out.len(), source.len());
        assert!(out.starts_with("enum Mood : NSInteger "), "{out}");
        assert!(out.ends_with("{\n    MoodHappy,\n};\n"));
    }

    #[test]
    fn rewrites_error_and_project_enums() {
        let out = rewrite("typedef NS_ERROR_ENUM(FooDomain, FooError) { A };").unwrap_or_default();
        assert!(out.starts_with("enum FooError : NSInteger "), "{out}");
        let out = rewrite("typedef X_ERROR_ENUM(NSInteger, XError, XDomain) { A };");
        assert!(out.is_some_and(|out| out.starts_with("enum XError : NSInteger ")));
    }

    #[test]
    fn leaves_other_typedefs_alone() {
        assert_eq!(rewrite("typedef int Count;\n"), None);
        assert_eq!(rewrite("typedef NS_ENUM(NSInteger,\n Mood) {};\n"), None);
    }
}
