//! `typedef NS_ENUM(Type, Name) { … };` (and `NS_OPTIONS`) is a macro that
//! tree-sitter-objc cannot read: the whole file would fail to parse. Before
//! parsing, each such header is rewritten to the enum it expands to,
//! `enum Name : Type`, padded with spaces to the same byte length so every
//! position after it is unchanged.

const MACROS: [&str; 2] = ["NS_ENUM(", "NS_OPTIONS("];

/// `source` with every `typedef NS_ENUM(T, N)` on one line rewritten, or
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
        let Some(macro_len) = MACROS
            .iter()
            .find(|m| gap > 0 && after.starts_with(**m))
            .map(|m| m.len())
        else {
            continue;
        };
        let args_start = from + gap + macro_len;
        let Some(close) = out[args_start..].find(')') else {
            continue;
        };
        let args = &out[args_start..args_start + close];
        let Some((ty, name)) = args.split_once(',') else {
            continue;
        };
        let (ty, name) = (ty.trim(), name.trim());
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
    fn leaves_other_typedefs_alone() {
        assert_eq!(rewrite("typedef int Count;\n"), None);
        assert_eq!(rewrite("typedef NS_ENUM(NSInteger,\n Mood) {};\n"), None);
    }
}
