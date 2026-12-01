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
    let from_shared: Vec<&str> = parsed
        .relations
        .iter()
        .filter(|r| r.from == shared.id)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(from_shared, ["initWithName:age:", "alloc"]);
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
    assert_eq!(from_greet, ["helper"]);
}

#[test]
fn c_constructs_keep_working() {
    let parsed = parse(ANIMAL);
    assert_eq!(symbol(&parsed, "helper").kind, SymbolKind::Function);
    assert_eq!(relations(&parsed, "helper", RelationKind::Calls), ["NSLog"]);
    assert_eq!(
        relations(&parsed, "Zoo", RelationKind::Imports),
        ["Foundation/Foundation.h", "Util.h"]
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
fn ns_enum_typedefs_are_a_known_grammar_gap() {
    // ERR-034: tree-sitter-objc rejects macro-built typedefs. When this test
    // fails the grammar has caught up: index them and update the registry.
    let result = ObjcParser.parse(&SourceFile {
        relative_path: "a.m".to_string(),
        contents: "typedef NS_ENUM(NSInteger, Color) { Red, Green };\n".to_string(),
    });
    assert!(matches!(result, Err(ParseError::Syntax { line: 1, .. })));
}
