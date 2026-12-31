//! The languages this project ships. `mct-cli`, `mct-mcp-server` and
//! `mct-eval` all index through [`build_registry`], so wiring a new
//! `mct-lang-*` crate in is one dependency in this crate's `Cargo.toml` and
//! one `register` line here — no binary can ship a different language set.

use std::sync::Arc;

use mct_core::{LanguageRegistry, TokenSourceRegistry};

pub fn build_registry() -> LanguageRegistry {
    let mut registry = LanguageRegistry::new();
    registry.register(Arc::new(mct_lang_rust::RustParser));
    registry.register(Arc::new(mct_lang_python::PythonParser));
    registry.register(Arc::new(mct_lang_java::JavaParser));
    registry.register(Arc::new(mct_lang_kotlin::KotlinParser));
    registry.register(Arc::new(mct_lang_csharp::CSharpParser));
    registry.register(Arc::new(mct_lang_js_ts::JsTsParser));
    registry.register(Arc::new(mct_lang_cpp::CppParser));
    registry.register(Arc::new(mct_lang_go::GoParser));
    registry.register(Arc::new(mct_lang_html::HtmlParser));
    registry.register(Arc::new(mct_lang_css::CssParser));
    registry.register(Arc::new(mct_lang_xml::XmlParser));
    registry.register(Arc::new(mct_lang_xaml::XamlParser));
    registry.register(Arc::new(mct_lang_bash::BashParser));
    registry.register(Arc::new(mct_lang_powershell::PowerShellParser));
    registry.register(Arc::new(mct_lang_php::PhpParser));
    registry.register(Arc::new(mct_lang_md::MarkdownParser));
    registry.register(Arc::new(mct_lang_lua::LuaParser));
    registry.register(Arc::new(mct_lang_gdscript::GdscriptParser));
    registry.register(Arc::new(mct_lang_c::CParser));
    registry.register(Arc::new(mct_lang_objc::ObjcParser));
    registry.register(Arc::new(mct_lang_swift::SwiftParser));
    registry.register(Arc::new(mct_lang_ruby::RubyParser));
    registry.register(Arc::new(mct_lang_dart::DartParser));
    registry.register(Arc::new(mct_lang_solidity::SolidityParser));
    registry.register(Arc::new(mct_lang_r::RParser));
    registry
}

/// Token sources for on-demand analyses such as `mct-cli duplicates`. Only
/// languages listed here are analyzed; the rest are reported as unsupported.
pub fn build_token_sources() -> TokenSourceRegistry {
    let mut registry = TokenSourceRegistry::new();
    registry.register(Arc::new(mct_lang_rust::RustTokenSource));
    registry.register(Arc::new(mct_lang_python::PythonTokenSource));
    registry.register(Arc::new(mct_lang_lua::LuaTokenSource));
    registry.register(Arc::new(mct_lang_gdscript::GdscriptTokenSource));
    registry.register(Arc::new(mct_lang_js_ts::JsTsTokenSource));
    registry.register(Arc::new(mct_lang_go::GoTokenSource));
    registry.register(Arc::new(mct_lang_java::JavaTokenSource));
    registry.register(Arc::new(mct_lang_kotlin::KotlinTokenSource));
    registry.register(Arc::new(mct_lang_csharp::CSharpTokenSource));
    registry.register(Arc::new(mct_lang_cpp::CppTokenSource));
    registry.register(Arc::new(mct_lang_php::PhpTokenSource));
    registry.register(Arc::new(mct_lang_bash::BashTokenSource));
    registry.register(Arc::new(mct_lang_powershell::PowerShellTokenSource));
    registry.register(Arc::new(mct_lang_c::CTokenSource));
    registry.register(Arc::new(mct_lang_objc::ObjcTokenSource));
    registry.register(Arc::new(mct_lang_swift::SwiftTokenSource));
    registry.register(Arc::new(mct_lang_ruby::RubyTokenSource));
    registry.register(Arc::new(mct_lang_dart::DartTokenSource));
    registry.register(Arc::new(mct_lang_solidity::SolidityTokenSource));
    registry.register(Arc::new(mct_lang_r::RTokenSource));
    registry
}

#[cfg(test)]
mod tests {
    // Test code: reads this repository's own crates/ directory, never
    // repo-input content.
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use std::fs;
    use std::path::Path;

    use super::{build_registry, build_token_sources};

    #[test]
    fn every_language_crate_in_the_workspace_is_registered() {
        // One `crates/mct-lang-*` crate is one language id (JS/TS included).
        // An implemented but unregistered parser is silently skipped by
        // `init`/`status` and by the MCP server.
        let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut lang_crates: Vec<String> = fs::read_dir(&crates_dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with("mct-lang-"))
            .collect();
        lang_crates.sort_unstable();
        assert!(!lang_crates.is_empty());

        let manifest = fs::read_to_string(crates_dir.join("mct-languages/Cargo.toml")).unwrap();
        for name in &lang_crates {
            assert!(
                manifest.contains(&format!("{name}.workspace = true")),
                "mct-languages/Cargo.toml does not depend on {name}"
            );
        }
        assert_eq!(
            build_registry().language_ids().len(),
            lang_crates.len(),
            "registered languages vs {lang_crates:?}"
        );
    }

    #[test]
    fn a_representative_extension_resolves_for_each_language() {
        let registry = build_registry();
        let pairs = [
            ("sh", "bash"),
            ("c", "c"),
            ("m", "objc"),
            ("swift", "swift"),
            ("rb", "ruby"),
            ("dart", "dart"),
            ("sol", "solidity"),
            ("r", "r"),
            ("hpp", "cpp"),
            ("cs", "csharp"),
            ("css", "css"),
            ("gd", "gdscript"),
            ("go", "go"),
            ("htm", "html"),
            ("java", "java"),
            ("tsx", "javascript_typescript"),
            ("kts", "kotlin"),
            ("lua", "lua"),
            ("md", "markdown"),
            ("php", "php"),
            ("psm1", "powershell"),
            ("pyi", "python"),
            ("rs", "rust"),
            ("xaml", "xaml"),
            ("xml", "xml"),
        ];
        for (extension, language) in pairs {
            let parser = registry
                .for_extension(extension)
                .unwrap_or_else(|| panic!("no parser registered for `.{extension}`"));
            assert_eq!(parser.language_id(), language, ".{extension}");
        }
        // A new language needs its own pair above.
        assert_eq!(registry.language_ids().len(), pairs.len());
    }

    #[test]
    fn token_sources_cover_their_parsers_ids() {
        let sources = build_token_sources();
        assert_eq!(
            sources.language_ids(),
            [
                "bash",
                "c",
                "cpp",
                "csharp",
                "dart",
                "gdscript",
                "go",
                "java",
                "javascript_typescript",
                "kotlin",
                "lua",
                "objc",
                "php",
                "powershell",
                "python",
                "r",
                "ruby",
                "rust",
                "solidity",
                "swift"
            ]
        );
        // A token source is selected by an indexed file's `language`, which
        // is its parser's id.
        let registry = build_registry();
        for id in sources.language_ids() {
            assert!(
                registry.language_ids().contains(&id),
                "token source {id} has no registered parser"
            );
            assert_eq!(sources.for_language(id).unwrap().language_id(), id);
        }
    }

    #[test]
    fn a_header_goes_to_the_language_it_is_written_in() {
        let registry = build_registry();
        let language = |contents: &str| {
            let (parser, parsed) = registry.parse_as(&mct_core::SourceFile {
                relative_path: "a.h".to_string(),
                contents: contents.to_string(),
            });
            (parser.unwrap().language_id(), parsed.is_ok())
        };
        assert_eq!(language("class Foo { int a; };\n"), ("cpp", true));
        assert_eq!(
            language("#import <a.h>\n@interface Foo : NSObject\n@end\n"),
            ("objc", true)
        );
        // clang takes `#import` in C and C++ too: alone it is no proof, and
        // neither is a framework only Objective-C reaches.
        for shared in [
            "#import \"dep.h\"\nint shared(void);\n",
            "#import \"dep.h\"\nclass Foo { int a; };\n",
            "#ifndef A_H\n#define A_H\n#import <CoreFoundation/CoreFoundation.h>\nint shared();\n#endif\n",
            "#ifdef __OBJC__\n#import <Foundation/Foundation.h>\n#endif\nint shared();\n",
            "#ifndef __cplusplus\n#import <Foundation/Foundation.h>\n#endif\nint shared();\n",
            "static const char *s = R\"(\n@end\n)\";\nint shared();\n",
        ] {
            assert_eq!(language(shared), ("cpp", true), "{shared}");
        }
        // C and C++ cannot compile these frameworks' headers.
        for objc in [
            "#import <Foundation/Foundation.h>\nextern NSString *const Name;\n",
            "#ifndef A_H\n#define A_H\n# import <UIKit/UIKit.h>\nint shared(void);\n#endif\n",
            // C++ cannot read the block type, so Objective-C gets the header.
            "#import \"dep.h\"\ntypedef void (^Done)(int);\n",
            "#ifdef __OBJC__\n@class Foo;\n#endif\nint shared();\n",
        ] {
            assert_eq!(language(objc), ("objc", true), "{objc}");
        }
        // What Objective-C cannot read stays C++.
        assert_eq!(
            language("#import <a.h>\nnamespace n { template <class T> class Foo {}; }\n"),
            ("cpp", true)
        );
        assert_eq!(language("@interface Foo : \n{{{\n"), ("objc", false));
    }
}
