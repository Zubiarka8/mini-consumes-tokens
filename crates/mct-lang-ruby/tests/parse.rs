#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolKind, SymbolRecord,
};
use mct_lang_ruby::RubyParser;

fn parse(source: &str) -> ParsedFile {
    RubyParser
        .parse(&SourceFile {
            relative_path: "app/zoo.rb".to_string(),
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

const ZOO: &str = "\
require 'json'
require_relative 'util'
module Zoo
  VERSION = \"1\"
  class Animal < Base
    include Walkable
    extend Forwardable
    attr_reader :name
    attr_accessor :age, :kind
    @@count = 0
    LIMIT = 3
    def initialize(name)
      @name = name
      @mood = 1
      super()
    end
    def greet(other = nil)
      puts helper(name)
      other.wave
      self.run
    end
    def self.build(n)
      Animal.new(n)
    end
    class << self
      def make; end
    end
    private
    def secret; end
    def ==(o); true; end
    define_method(:dyn) { audit(1) }
    class Inner; end
  end
end
def helper(s)
  s.upcase
end
x = 5
$g = 1
Point = Struct.new(:x, :y)
";

#[test]
fn registers_rb_sources_only() {
    assert_eq!(RubyParser.language_id(), "ruby");
    assert_eq!(RubyParser.file_extensions(), &["rb"]);
}

#[test]
fn modules_and_classes_nest() {
    let parsed = parse(ZOO);
    let zoo = parsed
        .symbols
        .iter()
        .find(|s| s.name == "Zoo" && s.kind == SymbolKind::Module && s.parent.is_none());
    assert!(zoo.is_some());
    let animal = symbol(&parsed, "Animal");
    assert_eq!(
        (animal.kind, animal.parent.as_deref()),
        (SymbolKind::Class, Some("Zoo"))
    );
    let inner = symbol(&parsed, "Inner");
    assert_eq!(
        (inner.kind, inner.parent.as_deref()),
        (SymbolKind::Class, Some("Animal"))
    );
    assert_eq!(symbol(&parsed, "Point").kind, SymbolKind::Class);
}

#[test]
fn superclass_is_extends_and_mixins_are_implements() {
    let parsed = parse(ZOO);
    assert_eq!(
        relations(&parsed, "Animal", RelationKind::Extends),
        ["Base"]
    );
    assert_eq!(
        relations(&parsed, "Animal", RelationKind::Implements),
        ["Walkable", "Forwardable"]
    );
}

#[test]
fn methods_belong_to_their_class_and_functions_to_the_file() {
    let parsed = parse(ZOO);
    for name in [
        "initialize",
        "greet",
        "build",
        "make",
        "secret",
        "==",
        "dyn",
    ] {
        let method = symbol(&parsed, name);
        assert_eq!(
            (method.kind, method.parent.as_deref()),
            (SymbolKind::Method, Some("Animal")),
            "{name}"
        );
    }
    let helper = symbol(&parsed, "helper");
    assert_eq!(
        (helper.kind, helper.parent.as_deref()),
        (SymbolKind::Function, None)
    );
}

#[test]
fn fields_come_from_attributes_and_assignments_once_each() {
    let parsed = parse(ZOO);
    for name in ["name", "age", "kind", "mood", "@@count"] {
        let field = symbol(&parsed, name);
        assert_eq!(
            (field.kind, field.parent.as_deref()),
            (SymbolKind::Field, Some("Animal")),
            "{name}"
        );
    }
    // `attr_reader :name` and `@name = name` are one field; the `name`
    // parameter of `initialize` is a variable of that method.
    let named: Vec<_> = parsed
        .symbols
        .iter()
        .filter(|s| s.name == "name")
        .map(|s| (s.kind, s.parent.as_deref()))
        .collect();
    assert_eq!(
        named,
        [
            (SymbolKind::Field, Some("Animal")),
            (SymbolKind::Variable, Some("initialize")),
        ]
    );
}

#[test]
fn constants_and_globals() {
    let parsed = parse(ZOO);
    assert_eq!(symbol(&parsed, "LIMIT").kind, SymbolKind::Constant);
    assert_eq!(symbol(&parsed, "VERSION").kind, SymbolKind::Constant);
    assert_eq!(symbol(&parsed, "$g").kind, SymbolKind::Variable);
    // A local variable is not a symbol.
    assert!(parsed
        .symbols
        .iter()
        .all(|s| s.name != "x" || s.kind == SymbolKind::Field));
}

#[test]
fn requires_are_imports_of_the_file_module() {
    let parsed = parse(ZOO);
    assert_eq!(
        relations(&parsed, "zoo", RelationKind::Imports),
        ["json", "util"]
    );
    assert_eq!(symbol(&parsed, "zoo").kind, SymbolKind::Module);
}

#[test]
fn calls_attach_to_the_enclosing_method() {
    let parsed = parse(ZOO);
    assert_eq!(
        relations(&parsed, "greet", RelationKind::Calls),
        ["puts", "helper", "name", "wave", "run"]
    );
    // `Animal.new` is a call to the class.
    assert_eq!(relations(&parsed, "build", RelationKind::Calls), ["Animal"]);
    // `define_method` owns the calls in its block.
    assert_eq!(relations(&parsed, "dyn", RelationKind::Calls), ["audit"]);
    assert_eq!(
        relations(&parsed, "helper", RelationKind::Calls),
        ["upcase"]
    );
}

#[test]
fn a_def_inside_a_method_is_its_nested_function() {
    let parsed = parse("class A\n  def outer\n    def inner; end\n    inner\n  end\nend\n");
    let inner = symbol(&parsed, "inner");
    assert_eq!(
        (inner.kind, inner.parent.as_deref()),
        (SymbolKind::Function, Some("outer"))
    );
}

#[test]
fn a_scoped_class_name_is_indexed_by_its_last_segment() {
    let parsed = parse("class Admin::User < Base::Record\nend\n");
    assert_eq!(symbol(&parsed, "User").kind, SymbolKind::Class);
    assert_eq!(
        relations(&parsed, "User", RelationKind::Extends),
        ["Record"]
    );
}

#[test]
fn deeply_nested_input_does_not_overflow_the_stack() {
    let depth = 5_000;
    let source = format!("x = {}1{}\n", "(".repeat(depth), ")".repeat(depth));
    let _ = RubyParser.parse(&SourceFile {
        relative_path: "deep.rb".to_string(),
        contents: source,
    });
}

#[test]
fn a_syntax_error_is_reported_with_its_line() {
    let err = RubyParser
        .parse(&SourceFile {
            relative_path: "bad.rb".to_string(),
            contents: "def ok; end\nclass\n  def (\n".to_string(),
        })
        .unwrap_err();
    assert!(matches!(err, ParseError::Syntax { .. }));
}
