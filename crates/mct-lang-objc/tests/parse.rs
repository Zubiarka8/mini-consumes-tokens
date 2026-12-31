#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolKind, SymbolRecord,
};
use mct_lang_objc::ObjcParser;

fn parse(source: &str) -> ParsedFile {
    ObjcParser
        .parse(&SourceFile {
            relative_path: "App/Zoo.m".to_string(),
            contents: source.to_string(),
        })
        .unwrap()
}

fn symbol<'a>(parsed: &'a ParsedFile, name: &str) -> &'a SymbolRecord {
    parsed
        .symbols
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no symbol `{name}` in {:?}", parsed.symbols))
}

fn relations<'a>(parsed: &'a ParsedFile, from: &str, kind: RelationKind) -> Vec<&'a str> {
    let id = symbol(parsed, from).id;
    parsed
        .relations
        .iter()
        .filter(|r| r.from == id && r.kind == kind)
        .map(|r| r.to_name.as_str())
        .collect()
}

const ANIMAL: &str = "\
#import <Foundation/Foundation.h>
#import \"Util.h\"
@protocol Greeter <NSObject>
- (void)greet:(NSString *)name;
@end
@interface Animal : NSObject <Greeter> {
    int _age;
}
@property (nonatomic, strong) NSString *name;
- (instancetype)initWithName:(NSString *)name age:(int)age;
+ (Animal *)shared;
@end
@implementation Animal
- (instancetype)initWithName:(NSString *)name age:(int)age {
    self = [super init];
    [self greet:name];
    NSLog(@\"hi\");
    return self;
}
+ (Animal *)shared { return [[Animal alloc] initWithName:@\"x\" age:1]; }
- (void)greet:(NSString *)name { helper(name); }
@end
void helper(NSString *s) { NSLog(@\"%@\", s); }
";

#[test]
fn registers_m_sources_only() {
    assert_eq!(ObjcParser.language_id(), "objc");
    assert_eq!(ObjcParser.file_extensions(), &["m"]);
}

#[test]
fn classes_protocols_and_their_inheritance() {
    let parsed = parse(ANIMAL);
    assert_eq!(symbol(&parsed, "Animal").kind, SymbolKind::Class);
    assert_eq!(symbol(&parsed, "Greeter").kind, SymbolKind::Interface);
    assert_eq!(
        relations(&parsed, "Animal", RelationKind::Extends),
        ["NSObject"]
    );
    assert_eq!(
        relations(&parsed, "Animal", RelationKind::Implements),
        ["Greeter"]
    );
    assert_eq!(
        relations(&parsed, "Greeter", RelationKind::Extends),
        ["NSObject"]
    );
    // The @interface declares the class: the @implementation adds no second row.
    let classes = parsed
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Class)
        .count();
    assert_eq!(classes, 1);
}

#[test]
fn methods_are_named_by_selector_under_their_class() {
    let parsed = parse(ANIMAL);
    for selector in ["initWithName:age:", "shared", "greet:"] {
        let method = parsed
            .symbols
            .iter()
            .find(|s| s.name == selector && s.parent.as_deref() == Some("Animal"))
            .unwrap_or_else(|| panic!("no method {selector}"));
        assert_eq!(method.kind, SymbolKind::Method);
    }
    let protocol_method = parsed
        .symbols
        .iter()
        .find(|s| s.name == "greet:" && s.parent.as_deref() == Some("Greeter"));
    assert!(protocol_method.is_some());
}

#[test]
fn properties_and_instance_variables_are_fields() {
    let parsed = parse(ANIMAL);
    for field in ["name", "_age"] {
        let s = symbol(&parsed, field);
        assert_eq!(
            (s.kind, s.parent.as_deref()),
            (SymbolKind::Field, Some("Animal"))
        );
    }
}

#[test]
fn messages_and_c_calls_are_calls_from_the_method() {
    let parsed = parse(ANIMAL);
    let init = parsed
        .symbols
        .iter()
        .find(|s| s.name == "initWithName:age:" && s.parent.is_some())
        .unwrap();
    let from_init: Vec<&str> = parsed
        .relations
        .iter()
        .filter(|r| r.from == init.id && r.kind == RelationKind::Calls)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(from_init, ["init", "greet:", "NSLog"]);
    // A message to a class, nested in another message, keeps both selectors.
    let shared = parsed
        .symbols
        .iter()
        .find(|s| s.name == "shared" && s.parent.is_some())
        .unwrap();
    let from_shared = |kind| -> Vec<&str> {
        parsed
            .relations
            .iter()
            .filter(|r| r.from == shared.id && r.kind == kind)
            .map(|r| r.to_name.as_str())
            .collect()
    };
    assert_eq!(
        from_shared(RelationKind::Calls),
        ["initWithName:age:", "alloc"]
    );
    // The class receiver `[Animal alloc]` is a use of the class.
    assert!(from_shared(RelationKind::References).contains(&"Animal"));
    let greet = parsed
        .symbols
        .iter()
        .find(|s| s.name == "greet:" && s.parent.as_deref() == Some("Animal"))
        .unwrap();
    let from_greet: Vec<&str> = parsed
        .relations
        .iter()
        .filter(|r| r.from == greet.id)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(from_greet, ["NSString", "helper"]);
}

#[test]
fn c_constructs_keep_working() {
    let parsed = parse(ANIMAL);
    assert_eq!(symbol(&parsed, "helper").kind, SymbolKind::Function);
    assert_eq!(relations(&parsed, "helper", RelationKind::Calls), ["NSLog"]);
    assert_eq!(
        relations(&parsed, "Zoo", RelationKind::Imports),
        ["Foundation/Foundation.h", "Util", "Util.h"]
    );
    assert_eq!(symbol(&parsed, "Zoo").kind, SymbolKind::Module);
}

#[test]
fn a_category_adds_methods_to_its_class_without_a_new_class() {
    let parsed = parse(
        "@interface Animal (Extras)\n- (void)extra;\n@end\n@implementation Animal (Extras)\n- (void)extra { [self run]; }\n@end\n",
    );
    assert!(parsed.symbols.iter().all(|s| s.kind != SymbolKind::Class));
    let extra: Vec<_> = parsed
        .symbols
        .iter()
        .filter(|s| s.name == "extra")
        .collect();
    // Declared in the category interface and defined here: one row.
    assert_eq!(extra.len(), 1);
    assert!(extra.iter().all(|s| s.parent.as_deref() == Some("Animal")));
}

#[test]
fn a_private_class_in_the_m_file_is_declared_by_its_implementation() {
    let parsed = parse("@implementation Hidden\n- (void)go {}\n@end\n");
    assert_eq!(symbol(&parsed, "Hidden").kind, SymbolKind::Class);
}

#[test]
fn blocks_attribute_their_messages_to_the_enclosing_method() {
    let parsed = parse(
        "@implementation A\n- (void)run { void (^b)(void) = ^{ [self stop]; }; b(); }\n@end\n",
    );
    assert_eq!(
        relations(&parsed, "run", RelationKind::Calls),
        ["stop", "b"]
    );
}

#[test]
fn a_syntax_error_is_reported_with_its_line() {
    let err = ObjcParser
        .parse(&SourceFile {
            relative_path: "bad.m".to_string(),
            contents: "@implementation A\n- (void)run { [self \n@end\n".to_string(),
        })
        .unwrap_err();
    assert!(matches!(err, ParseError::Syntax { .. }));
}

#[test]
fn ns_enum_and_ns_options_typedefs_are_enums() {
    // ERR-034: tree-sitter-objc rejects macro-built typedefs, so the parser
    // rewrites them to `enum Name : Type` before parsing.
    let parsed = parse(
        "typedef NS_ENUM(NSInteger, Color) { Red, Green };\n\
         typedef NS_OPTIONS(NSUInteger, Flags) { FlagA = 1 << 0 };\n\
         void after(void) {}\n",
    );
    assert_eq!(symbol(&parsed, "Color").kind, SymbolKind::Enum);
    assert_eq!(symbol(&parsed, "Green").parent.as_deref(), Some("Color"));
    assert_eq!(symbol(&parsed, "Flags").kind, SymbolKind::Enum);
    // The rewrite keeps every byte where it was.
    assert_eq!(symbol(&parsed, "after").location.line, 3);
}

#[test]
fn a_method_records_its_parameters_and_return_type() {
    let parsed = parse(
        "@implementation A\n+ (instancetype)named:(NSString *)name count:(NSInteger)n {\n    return nil;\n}\n- go {}\n@end\n",
    );
    let detail = |name: &str| {
        let id = symbol(&parsed, name).id;
        parsed
            .symbol_details
            .iter()
            .find(|d| d.symbol == id)
            .expect("method has details")
    };
    let named = detail("named:count:");
    let params: Vec<_> = named
        .parameters
        .iter()
        .map(|p| {
            (
                p.name.as_deref(),
                p.type_text.as_ref().map(|t| t.text.as_str()),
            )
        })
        .collect();
    assert_eq!(
        params,
        [
            (Some("name"), Some("NSString *")),
            (Some("n"), Some("NSInteger"))
        ]
    );
    assert_eq!(
        named.return_type.as_ref().map(|t| t.text.as_str()),
        Some("instancetype")
    );
    assert_eq!(named.modifiers, [mct_core::Modifier::Static]);
    // No written `(Type)`: the implicit `id` is not inferred.
    assert_eq!(detail("go").return_type, None);
}

#[test]
fn instance_variables_of_an_implementation_are_fields() {
    let parsed = parse("@implementation W {\n    NSArray *_items;\n    int _a, _b;\n}\n@end\n");
    for name in ["_items", "_a", "_b"] {
        let field = symbol(&parsed, name);
        assert_eq!(field.kind, SymbolKind::Field);
        assert_eq!(field.parent.as_deref(), Some("W"));
    }
}

#[test]
fn an_extension_adds_protocols_without_declaring_the_class_again() {
    let parsed = parse(
        "@interface W : NSObject\n@end\n@interface W () <P>\n- (void)f;\n@end\n@interface W (C) <Q>\n@end\n",
    );
    let classes = parsed
        .symbols
        .iter()
        .filter(|s| s.name == "W" && s.kind == SymbolKind::Class);
    assert_eq!(classes.count(), 1);
    let adopted: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Implements)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(adopted, ["P", "Q"]);
}

#[test]
fn a_type_parameter_is_not_an_adopted_protocol() {
    let parsed = parse("@interface Box<__covariant T> : NSObject <P>\n@end\n");
    assert_eq!(relations(&parsed, "Box", RelationKind::Implements), ["P"]);
}

#[test]
fn selectors_types_properties_and_modules_are_references() {
    let parsed = parse(
        "@import Foundation.NSString;\n@implementation W\n- (Out *)go:(In *)x {\n    [t run:@selector(tick: at:)];\n    self.title = Cache.shared;\n    return other.size;\n}\n@end\n",
    );
    let used = relations(&parsed, "go:", RelationKind::References);
    for name in ["tick:at:", "title", "Cache", "Out", "In"] {
        assert!(used.contains(&name), "{name} missing from {used:?}");
    }
    assert!(!used.contains(&"size"), "the type of `other` is unknown");
    let imports: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Imports)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(imports, ["Foundation.NSString"]);
}

#[test]
fn an_annotated_header_is_read_with_its_positions() {
    let parsed = parse(
        "#import \"a.h\"\nNS_ASSUME_NONNULL_BEGIN\nNS_SWIFT_NAME(Thing)\n@interface W : NSObject\n- (void)f:(int)a NS_REQUIRES_SUPER;\n@end\nNS_ASSUME_NONNULL_END\n",
    );
    assert_eq!(symbol(&parsed, "W").location.line, 4);
    assert_eq!(symbol(&parsed, "f:").parent.as_deref(), Some("W"));
}

#[test]
fn a_test_suite_between_wrapper_macros_is_read() {
    let parsed = parse("SpecBegin(Foo)\ndescribe(@\"x\", ^{ run(); });\nSpecEnd\n");
    assert!(parsed.relations.iter().any(|r| r.to_name == "run"));
}

#[test]
fn a_conditional_that_splits_a_statement_is_read() {
    let parsed = parse(
        "@implementation W\n- (void)f {\n    if (a) { g(); }\n#if X\n    else if (b) { h(); }\n#endif\n    RETURN_AS(NSString *, x);\n}\n@end\n",
    );
    assert_eq!(relations(&parsed, "f", RelationKind::Calls), ["g", "h"]);
    assert!(parsed.symbols.iter().all(|s| s.name != "if"));
}

#[test]
fn a_quoted_import_is_pinned_to_the_file_beside_it() {
    let parsed = parse("#import \"../b/Cell.h\"\n#import <a/B.h>\n");
    let paths: Vec<_> = parsed
        .relation_targets
        .iter()
        .map(|t| t.path.as_deref())
        .collect();
    assert_eq!(paths.len(), 1);
    assert!(
        paths[0].is_some_and(|p| p.ends_with("b/Cell.h")),
        "{paths:?}"
    );
}

#[test]
fn members_inside_a_conditional_belong_to_the_class() {
    let parsed = parse(
        "@interface W : NSObject\n#if X\n- (void)a;\n@property int p;\n#else\n- (void)b;\n#endif\n@end\n@implementation W\n#if X\n- (void)a { k(); }\n#endif\n@end\n",
    );
    for name in ["a", "b", "p"] {
        assert_eq!(symbol(&parsed, name).parent.as_deref(), Some("W"));
    }
    assert_eq!(parsed.symbols.iter().filter(|s| s.name == "a").count(), 1);
    assert_eq!(relations(&parsed, "a", RelationKind::Calls), ["k"]);
}

#[test]
fn values_and_protocols_used_in_an_expression_are_references() {
    let parsed = parse(
        "@implementation W\n- (void)f {\n    id<P> x = nil;\n    r(&cb);\n    r(c ? yes : no);\n    r((void *)raw);\n    [x add:kA to:x];\n    g(@{kB: @[kC]}, @protocol(Q));\n}\n@end\n",
    );
    assert_eq!(
        relations(&parsed, "f", RelationKind::References),
        ["P", "cb", "yes", "no", "raw", "kA", "kB", "kC", "Q"]
    );
    assert!(parsed.relations.iter().all(|r| r.to_name != "protocol"));
}

#[test]
fn static_functions_and_variables_of_a_source_file_are_file_scoped() {
    let source = "static int hidden(void);\nstatic int count;\nint open_one(void) { static int inner; return 0; }\nint hidden(void) { return count; }\n@implementation A\nstatic void between(void) {}\n- (void)count {}\n@end\n";
    let scoped = |path: &str| {
        let file = SourceFile {
            relative_path: path.to_string(),
            contents: source.to_string(),
        };
        let parsed = ObjcParser.parse(&file).unwrap();
        let ids = parsed.file_scoped.iter();
        ids.map(|id| {
            let symbol = parsed.symbols.iter().find(|s| s.id == *id).unwrap();
            format!("{}:{}", symbol.name, symbol.location.line)
        })
        .collect::<Vec<_>>()
    };
    assert_eq!(
        scoped("a.m"),
        ["hidden:1", "count:2", "hidden:4", "between:6"]
    );
    assert!(scoped("a.h").is_empty());
}

#[test]
fn annotation_words_are_not_references() {
    let parsed = parse(
        "@interface W : NSObject\n@property (nonatomic, nonnull) X *p;\n@end\n@implementation W\n- (nonnull X *)f:(nullable Y *)y g:(null_unspecified Z *)z b:(void (__attribute__((noescape)) ^)(void))b {}\n- (nonnull instancetype)h {}\n- (nonnull)i:(inout nonnull X *)x j:(__attribute__((noescape)) void (^)(void))b {}\n@end\nvoid c(int *p __attribute__((nonnull)), __attribute__((noescape)) void (^b)(void)) {}\n",
    );
    let used = |from: &str| relations(&parsed, from, RelationKind::References);
    assert_eq!(used("f:g:b:"), ["X", "Y", "Z"]);
    assert!(used("h").is_empty());
    assert_eq!(used("i:j:"), ["X"]);
    assert!(used("c").is_empty());
    for word in ["nonnull", "nullable", "null_unspecified", "noescape"] {
        assert!(parsed.relations.iter().all(|r| r.to_name != word), "{word}");
    }
}

/// clang accepts each of these: the words are not reserved. The grammar keeps
/// `nullable` for itself where a type or a declared name is expected.
#[test]
fn annotation_words_that_name_a_declaration_are_references() {
    for word in ["noescape", "nonnull", "null_unspecified"] {
        let parsed = parse(&format!(
            "int {word};\nint value(void) {{ return {word}; }}\nint *address(void) {{ return &{word}; }}\nvoid argument(void) {{ sink({word}); }}\n"
        ));
        for from in ["value", "address", "argument"] {
            let used = relations(&parsed, from, RelationKind::References);
            assert_eq!(used, [word], "{from}");
        }

        let parsed = parse(&format!(
            "typedef int {word};\n{word} make(void) {{ return ({word})3; }}\n@implementation W\n- (const {word})m:(void (^)({word} x))b {{ {word} v; }}\n@end\n"
        ));
        let used = |from: &str| relations(&parsed, from, RelationKind::References);
        assert!(used("make").contains(&word), "{word}");
        assert_eq!(used("m:"), [word; 3]);

        let parsed = parse(&format!(
            "static void {word}(int *p) {{}}\nvoid f(void) {{ __attribute__((cleanup({word}))) int v = 0; {word}(&v); }}\n"
        ));
        assert_eq!(relations(&parsed, "f", RelationKind::References), [word]);
        assert!(relations(&parsed, "f", RelationKind::Calls).contains(&word));
    }
    let parsed = parse("int use(void) { return nullable; }\n");
    assert_eq!(
        relations(&parsed, "use", RelationKind::References),
        ["nullable"]
    );
}
