//! What a bare word is, constant uses, aliases, and the members of types
//! built by a call.

// Test code: an unwrap()/expect() here means a broken test precondition.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolKind};
use mct_lang_ruby::RubyParser;

fn parse(source: &str) -> ParsedFile {
    RubyParser
        .parse(&SourceFile {
            relative_path: "shop/cart.rb".into(),
            contents: source.into(),
        })
        .unwrap()
}

/// The targets of `kind` from the symbol `from`, in source order.
fn targets(parsed: &ParsedFile, from: &str, kind: RelationKind) -> Vec<String> {
    let id = parsed.symbols.iter().find(|s| s.name == from).unwrap().id;
    parsed
        .relations
        .iter()
        .filter(|r| r.from == id && r.kind == kind)
        .map(|r| r.to_name.clone())
        .collect()
}

/// `(kind, parent)` of every symbol named `name`.
fn rows<'p>(parsed: &'p ParsedFile, name: &str) -> Vec<(SymbolKind, Option<&'p str>)> {
    parsed
        .symbols
        .iter()
        .filter(|s| s.name == name)
        .map(|s| (s.kind, s.parent.as_deref()))
        .collect()
}

fn evidence<'p>(
    parsed: &'p ParsedFile,
    kind: RelationKind,
    to: &str,
) -> Option<&'p RelationTarget> {
    let index = parsed
        .relations
        .iter()
        .position(|r| r.kind == kind && r.to_name == to)
        .unwrap();
    parsed.relation_targets.iter().find(|t| t.relation == index)
}

fn calls_of(body: &str) -> Vec<String> {
    let source = format!("def m(arg, opt = default_opt, key: default_key)\n{body}\nend\n");
    let mut calls = targets(&parse(&source), "m", RelationKind::Calls);
    assert_eq!(calls[..2], ["default_opt", "default_key"]);
    calls.split_off(2)
}

#[test]
fn a_bare_word_is_a_call_until_something_binds_it() {
    assert_eq!(calls_of("total\ntotal = 1\ntotal"), ["total"]);
    assert_eq!(calls_of("arg; opt; key; other"), ["other"]);
    assert_eq!(calls_of("a, (b, *c) = list\na; b; c"), ["list"]);
    assert_eq!(calls_of("n ||= seed\nn"), ["seed"]);
    assert_eq!(calls_of("for i in items do i end"), ["items"]);
    assert_eq!(calls_of("begin; run; rescue Bad => e; e; end"), ["run"]);
    assert_eq!(calls_of("\"#{word}\"; {word:}; {arg:}"), ["word", "word"]);
    assert_eq!(calls_of("__FILE__; __method__"), ["__method__"]);
}

#[test]
fn a_block_sees_outer_locals_and_keeps_its_own() {
    assert_eq!(
        calls_of("x = 1\neach { |y, k: z; w| x; y; k; w }\ny"),
        ["each", "z", "y"]
    );
    assert_eq!(calls_of("f = ->(q) { q; p1 }\nf"), Vec::<String>::new());
    assert_eq!(calls_of("each { _1; it }"), ["each"]);
}

#[test]
fn a_def_or_class_sees_no_outer_local() {
    let parsed = parse("x = 1\ndef m = x\nclass A\n  x\nend\nx\n");
    assert_eq!(targets(&parsed, "m", RelationKind::Calls), ["x"]);
    assert_eq!(targets(&parsed, "A", RelationKind::Calls), ["x"]);
    assert!(targets(&parsed, "cart", RelationKind::Calls).is_empty());
}

#[test]
fn patterns_and_named_groups_bind_locals() {
    let body = "case arg
in {name:, age: Integer => n} if ready then name; n
in [first, *rest, ^arg] then first; rest
in Point(px) then px
end
arg => {city:}
city
if /(?<year>\\d+)-(?<day>\\d+)/ =~ arg then year; day end";
    assert_eq!(calls_of(body), ["ready"]);
    let parsed = parse(&format!("def m(arg)\n{body}\nrescue Bad => error\nend\n"));
    for name in ["name", "n", "first", "rest", "px", "city", "error"] {
        assert_eq!(
            rows(&parsed, name),
            [(SymbolKind::Variable, Some("m"))],
            "{name}"
        );
    }
}

#[test]
fn every_use_of_a_constant_is_a_reference() {
    let parsed = parse(
        "def m(x)
  Store::Item.find(LIMIT)
  Store::Cart.new
  x.is_a?(::Item)
rescue Net::Error
end
class Store::Box < Base::Case
  include Sized::Fast
end
",
    );
    assert_eq!(
        targets(&parsed, "m", RelationKind::References),
        ["Item", "Store", "LIMIT", "Store", "Item", "Error", "Net"]
    );
    assert_eq!(
        targets(&parsed, "m", RelationKind::Calls),
        ["find", "Cart", "is_a?"]
    );
    // What `<` and `include` name has its own relation; only its scope is a use.
    assert_eq!(targets(&parsed, "Box", RelationKind::Extends), ["Case"]);
    assert_eq!(targets(&parsed, "Box", RelationKind::Implements), ["Fast"]);
    assert_eq!(
        targets(&parsed, "Box", RelationKind::References),
        ["Base", "Sized"]
    );
}

#[test]
fn a_superclass_expression_names_its_class_or_nothing() {
    let parsed = parse(
        "class A < Record::Migration[7.0]; end
class B < Struct.new(:left, :right) do def sum = left; end; end
class C < pick(Base); end
",
    );
    assert_eq!(targets(&parsed, "A", RelationKind::Extends), ["Migration"]);
    assert_eq!(targets(&parsed, "B", RelationKind::Extends), ["Struct"]);
    assert_eq!(rows(&parsed, "right"), [(SymbolKind::Field, Some("B"))]);
    assert_eq!(rows(&parsed, "sum"), [(SymbolKind::Method, Some("B"))]);
    assert!(targets(&parsed, "C", RelationKind::Extends).is_empty());
    assert_eq!(targets(&parsed, "C", RelationKind::Calls), ["pick"]);
}

#[test]
fn a_type_built_by_a_call_owns_its_members() {
    let parsed = parse(
        "module Shop
  Line = Struct.new(:price, :count) do
    def total = price * count
  end
  Point = Data.define(:x)
  Failure = Class.new(Base::Error) { def code = 1 }
  Mixin = Module.new { def mixed = 1 }
end
Shop::LIMIT = 3
",
    );
    assert_eq!(rows(&parsed, "Line"), [(SymbolKind::Class, Some("Shop"))]);
    assert_eq!(rows(&parsed, "price"), [(SymbolKind::Field, Some("Line"))]);
    assert_eq!(rows(&parsed, "total"), [(SymbolKind::Method, Some("Line"))]);
    assert_eq!(
        targets(&parsed, "total", RelationKind::Calls),
        ["price", "count"]
    );
    assert_eq!(rows(&parsed, "x"), [(SymbolKind::Field, Some("Point"))]);
    assert_eq!(
        targets(&parsed, "Failure", RelationKind::Extends),
        ["Error"]
    );
    assert_eq!(
        rows(&parsed, "code"),
        [(SymbolKind::Method, Some("Failure"))]
    );
    assert_eq!(rows(&parsed, "Mixin"), [(SymbolKind::Module, Some("Shop"))]);
    assert_eq!(
        rows(&parsed, "LIMIT"),
        [(SymbolKind::Constant, Some("Shop"))]
    );
}

#[test]
fn every_assignment_form_sets_fields_and_constants() {
    let parsed = parse(
        "class A
  ONE, TWO = 1, 2
  MAYBE ||= 3
  def set
    @a, @b = 1, 2
    @c ||= 3
    @@d += 1
  end
  def cache = @cache ||= build
end
",
    );
    for name in ["ONE", "TWO", "MAYBE"] {
        assert_eq!(
            rows(&parsed, name),
            [(SymbolKind::Constant, Some("A"))],
            "{name}"
        );
    }
    for name in ["a", "b", "c", "@@d"] {
        assert_eq!(
            rows(&parsed, name),
            [(SymbolKind::Field, Some("A"))],
            "{name}"
        );
    }
    // A method's own cache would only compete with the method.
    assert_eq!(rows(&parsed, "cache"), [(SymbolKind::Method, Some("A"))]);
}

#[test]
fn an_alias_is_a_method_that_refers_to_the_old_one() {
    let parsed = parse(
        "class A
  def size = 1
  alias length size
  alias_method :count, :size
  alias $new $old
end
def top = 1
alias other top
",
    );
    for name in ["length", "count"] {
        assert_eq!(
            rows(&parsed, name),
            [(SymbolKind::Method, Some("A"))],
            "{name}"
        );
        assert_eq!(targets(&parsed, name, RelationKind::References), ["size"]);
    }
    assert_eq!(rows(&parsed, "other"), [(SymbolKind::Function, None)]);
    assert!(rows(&parsed, "$new").is_empty());
}

#[test]
fn a_call_on_self_is_pinned_to_what_its_type_defines() {
    let parsed = parse(
        "class A
  attr_reader :rate
  def run(x)
    mine
    self.rate
    inherited
    x.foreign
  end
  def mine = 1
  def foreign = 1
end
",
    );
    let mine = evidence(&parsed, RelationKind::Calls, "mine").unwrap();
    // The file, name and kind say which one: see `pin_self_uses`.
    assert_eq!(mine.qualifier, None);
    assert_eq!(mine.path.as_deref(), Some("shop/cart.rb"));
    assert_eq!(mine.kind, Some(SymbolKind::Method));
    let rate = evidence(&parsed, RelationKind::Calls, "rate").unwrap();
    assert_eq!(rate.kind, Some(SymbolKind::Field));
    // Another class may define these.
    assert!(evidence(&parsed, RelationKind::Calls, "inherited").is_none());
    assert!(evidence(&parsed, RelationKind::Calls, "foreign").is_none());
}

#[test]
fn a_symbol_naming_a_method_of_the_type_is_a_reference() {
    let parsed = parse(
        "class A
  before_action :check, only: [:show], if: :ready?
  validates :title
  def check; end
  def show = rows.map(&:name)
  def ready? = true
end
def task = 1
let(:task) { 1 }
method(:task)
x.send(:elsewhere)
",
    );
    let mut names = targets(&parsed, "A", RelationKind::References);
    names.sort();
    assert_eq!(names, ["check", "ready?", "show"]);
    assert_eq!(
        targets(&parsed, "show", RelationKind::Calls),
        ["map", "rows", "name"]
    );
    assert_eq!(
        targets(&parsed, "cart", RelationKind::References),
        ["task", "elsewhere"]
    );
}

#[test]
fn only_a_literal_path_is_an_import() {
    let parsed = parse(
        "autoload :Item, 'shop/item'
require_relative \"#{dir}/extra\"
load path
f.(1)
",
    );
    assert_eq!(targets(&parsed, "cart", RelationKind::Imports), ["item"]);
    assert_eq!(
        targets(&parsed, "cart", RelationKind::Calls),
        ["require_relative", "dir", "load", "path", "call", "f"]
    );
}

/// Every relation named `to` that is pinned, as its `(caller, kind)`.
fn pinned(parsed: &ParsedFile, to: &str) -> Vec<String> {
    parsed
        .relation_targets
        .iter()
        .filter(|t| t.path.is_some())
        .map(|t| &parsed.relations[t.relation])
        .filter(|r| r.to_name == to)
        .map(|r| {
            let from = parsed.symbols.iter().find(|s| s.id == r.from).unwrap();
            from.name.clone()
        })
        .collect()
}

#[test]
fn it_is_a_parameter_only_of_a_block_without_any() {
    assert_eq!(calls_of("it"), ["it"]);
    assert_eq!(calls_of("_1"), ["_1"]);
    assert_eq!(calls_of("run { it; _1 }"), ["run"]);
    assert_eq!(
        calls_of("-> { it }\nf = lambda { it }"),
        Vec::<String>::new()
    );
    assert_eq!(calls_of("run { |x| it }"), ["run", "it"]);
    assert_eq!(calls_of("run { || it }"), ["run", "it"]);
    assert_eq!(calls_of("->(x) { it }"), ["it"]);
    assert_eq!(calls_of("run { each { |x| it } }"), ["run", "each", "it"]);
    assert_eq!(calls_of("run { it() }"), ["run", "it"]);
    assert_eq!(calls_of("it = 1\nit"), Vec::<String>::new());
    let parsed = parse("def it; 42; end\ndef demo; it; end\nrun { def inner; it; end }\n");
    assert_eq!(pinned(&parsed, "it"), ["demo", "inner"]);
}

#[test]
fn only_a_real_named_group_binds_a_local() {
    let after = |regex: &str| calls_of(&format!("{regex} =~ arg\nghost"));
    for binds in [
        "/(?<ghost>x)/",
        "/(?'ghost'x)/",
        "/[a-z](?<ghost>x)/",
        "/[\\]](?<ghost>x)/",
        "/\\[(?<ghost>x)/",
        "/#(?<ghost>x)/",
        "%r{(?<ghost>x)}x",
    ] {
        assert_eq!(after(binds), Vec::<String>::new(), "{binds}");
    }
    for plain in [
        "/[(?<ghost>]/",
        "/[a[b](?<ghost>]/",
        "/\\(?<ghost>x/",
        "/(?#(?<ghost>x)/",
        "/a # (?<ghost>x)\n/x",
        "/(?<=ghost>)/",
        "/(?<Ghost>x)/",
    ] {
        assert_eq!(after(plain), ["ghost"], "{plain}");
    }
    assert_eq!(after("/#{arg}(?<ghost>x)/"), ["ghost"]);
}

#[test]
fn a_call_on_self_is_pinned_to_its_own_level() {
    let parsed = parse(
        "class A
  attr_reader :size
  def foo; end
  def self.make; end
  def self.bar; foo; make; size; end
  def baz; foo; make; size; end
  foo
  make
  class << self
    attr_accessor :pool
    def qux; foo; make; pool; end
  end
end
",
    );
    assert_eq!(pinned(&parsed, "foo"), ["baz"]);
    assert_eq!(pinned(&parsed, "make"), ["bar", "A", "qux"]);
    assert_eq!(pinned(&parsed, "size"), ["baz"]);
    assert_eq!(pinned(&parsed, "pool"), ["qux"]);
}

#[test]
fn a_pin_names_the_type_only_when_the_file_repeats_the_name() {
    let parsed = parse(
        "class A
  def run = same
  def same = 1
end
class B
  def same = 2
end
",
    );
    let same = evidence(&parsed, RelationKind::Calls, "same").unwrap();
    assert_eq!(same.qualifier.as_deref(), Some("A"));
}

#[test]
fn code_in_a_header_is_walked() {
    let parsed = parse(
        "def helper = 7
class A < Base[helper()]
  define_method(:x, build(Part))
  def Other.y = 1
end
",
    );
    assert_eq!(targets(&parsed, "A", RelationKind::Extends), ["Base"]);
    assert_eq!(
        targets(&parsed, "A", RelationKind::Calls),
        ["helper", "build"]
    );
    assert_eq!(
        targets(&parsed, "A", RelationKind::References),
        ["Part", "Other"]
    );
}

/// Whether the call to `name` in `def self.run` of a module with `body` is
/// pinned. Ruby raises NameError for each one that is not.
fn reaches(body: &str, name: &str) -> bool {
    let parsed = parse(&format!(
        "module M\n{body}\n  def self.run; {name}; end\nend\n"
    ));
    pinned(&parsed, name).contains(&"run".to_string())
}

#[test]
fn module_function_with_names_exports_only_those() {
    let named = "  def foo; end\n  def bar; end\n  module_function :foo";
    assert!(reaches(named, "foo"));
    assert!(!reaches(named, "bar"));
    for given in ["'foo'", "[:foo]", ":other, :foo"] {
        let body = format!("  def foo; end\n  def bar; end\n  module_function {given}");
        assert!(reaches(&body, "foo"), "{given}");
        assert!(!reaches(&body, "bar"), "{given}");
    }
    let inline = "  module_function def foo; end\n  def bar; end";
    assert!(reaches(inline, "foo"));
    assert!(!reaches(inline, "bar"));
}

#[test]
fn a_bare_module_function_exports_what_follows_it() {
    let body = "  def early; end
  module_function
  def foo; end
  private def inline; end
  define_method(:built) { 1 }
  attr_reader :size
  class << self
    private
    def own; end
  end
  def still; end
  private
  def hidden; end";
    for name in ["foo", "inline", "built", "own", "still"] {
        assert!(reaches(body, name), "{name}");
    }
    for name in ["early", "size", "hidden"] {
        assert!(!reaches(body, name), "{name}");
    }
    // It ends with the body it is in, and does not enter a nested one.
    assert!(!reaches(
        "  module_function\nend\nmodule M\n  def foo; end",
        "foo"
    ));
    let nested = parse(
        "module M
  module_function
  module Inner
    def foo; end
    def self.run; foo; end
  end
end
",
    );
    assert!(pinned(&nested, "foo").is_empty());
}

#[test]
fn extend_self_puts_every_instance_method_on_the_module() {
    let body = "  def early; end\n  extend self\n  attr_reader :size\n  def foo; end";
    for name in ["early", "size", "foo"] {
        assert!(reaches(body, name), "{name}");
    }
    // A class that includes the module has no `helper`.
    let parsed = parse(
        "module M
  extend self
  def self.helper; end
  def foo; helper; end
end
",
    );
    assert!(pinned(&parsed, "helper").is_empty());
}

#[test]
fn a_method_of_the_other_level_is_only_a_candidate() {
    let member = |source: &str| {
        evidence(&parse(source), RelationKind::Calls, "foo").is_some_and(|t| t.member)
    };
    assert!(member(
        "class A\n  def foo; end\n  def self.run; foo; end\nend\n"
    ));
    assert!(member(
        "class A\n  def self.foo; end\n  def run; foo; end\nend\n"
    ));
    assert!(!member("class A\n  def self.run; foo; end\nend\n"));
    // A block in the body may run on an instance.
    assert!(!member(
        "class A\n  def foo; end\n  check { foo }\n  on -> { foo }\nend\n"
    ));
    assert!(member(
        "class A\n  def foo; end\n  def self.run; each { foo }; end\nend\n"
    ));
    // Every object has the functions of the file.
    assert!(!member(
        "def foo; end\nclass A\n  def foo; end\n  def self.run; foo; end\nend\n"
    ));
}

/// Whether the call to `name` from `from` is pinned to a method, or kept from
/// resolving by name alone.
fn outcome(source: &str, from: &str, name: &str) -> &'static str {
    let parsed = parse(source);
    let id = parsed.symbols.iter().find(|s| s.name == from).unwrap().id;
    let relation = parsed
        .relations
        .iter()
        .position(|r| r.from == id && r.kind == RelationKind::Calls && r.to_name == name)
        .unwrap();
    match parsed
        .relation_targets
        .iter()
        .find(|t| t.relation == relation)
    {
        Some(target) if target.path.is_some() => "pinned",
        Some(target) if target.member => "member",
        _ => "by name",
    }
}

/// `class A` with a method `t` of the type, `i` of its instances, and `body`.
fn in_a(body: &str) -> String {
    format!("class A\n  def self.t; end\n  def i; end\n{body}\nend\n")
}

#[test]
fn a_method_of_the_type_reaches_the_type() {
    for body in [
        "class << self; def run; t; end; end",
        "class << A; def run; t; end; end",
        "def self.run; t; end",
        "def A.run; t; end",
        "class << self; define_method(:run) { t }; end",
        "def self.setup; class << self; def run; t; end; end; end",
    ] {
        assert_eq!(outcome(&in_a(body), "run", "t"), "pinned", "{body}");
        assert_eq!(
            outcome(
                &in_a(&body.replace("t; end", "i; end").replace("{ t }", "{ i }")),
                "run",
                "i"
            ),
            "member",
            "{body}"
        );
    }
}

/// Ruby raises NameError for each call here.
#[test]
fn a_method_of_another_object_reaches_nothing_of_the_type() {
    for name in ["t", "i"] {
        for body in [
            format!("class << Object.new; def run; {name}; end; end"),
            format!("class << OBJ; def run; {name}; end; end"),
            format!("class << OBJ; define_method(:run) {{ {name} }}; end"),
            format!("def OBJ.run; {name}; end"),
            format!("def setup(o); def o.run; {name}; end; end"),
            format!("def setup(o); class << o; def run; {name}; end; end; end"),
        ] {
            assert_eq!(outcome(&in_a(&body), "run", name), "member", "{body}");
        }
    }
    // Nor do the type and its instances reach a method of the object.
    for def in ["def self.run", "def run"] {
        for object in [
            "class << OBJ; def own; end; end",
            "class << OBJ; alias own to_s; end",
            "def OBJ.own; end",
        ] {
            let body = format!("{object}\n{def}; own; end");
            assert_eq!(outcome(&in_a(&body), "run", "own"), "member", "{body}");
        }
    }
    let accessor = in_a("class << OBJ; attr_reader :own; end\ndef self.run; own; end");
    assert_ne!(outcome(&accessor, "run", "own"), "pinned");
}

#[test]
fn methods_of_one_object_reach_each_other() {
    for body in [
        "class << Object.new; def own; end; def run; own; end; end",
        "def OBJ.own; end\ndef OBJ.run; own; end",
        "class << OBJ; def own; end; end\nclass << OBJ; def run; own; end; end",
    ] {
        assert_eq!(outcome(&in_a(body), "run", "own"), "pinned", "{body}");
    }
    // The same expression twice is two objects.
    let two = "class << Object.new; def own; end; end\nclass << Object.new; def run; own; end; end";
    assert_eq!(outcome(&in_a(two), "run", "own"), "member");
}

#[test]
fn a_singleton_class_in_an_instance_method_is_of_the_instance() {
    let body = |name| {
        in_a(&format!(
            "def setup; class << self; def run; {name}; end; end; end"
        ))
    };
    assert_eq!(outcome(&body("i"), "run", "i"), "pinned");
    assert_eq!(outcome(&body("t"), "run", "t"), "member");
}

#[test]
fn the_body_of_a_singleton_class_is_not_the_type() {
    assert_eq!(outcome(&in_a("class << self; t; end"), "A", "t"), "member");
}

#[test]
fn every_object_reaches_a_function_of_the_file() {
    let function = "def foo; end\n";
    for object in [
        "def OBJ.run; foo; end",
        "class << OBJ; def run; foo; end; end",
    ] {
        assert_eq!(
            outcome(&format!("{function}{object}\n"), "run", "foo"),
            "pinned"
        );
        let inside = format!("{function}class A\n{object}\nend\n");
        assert_eq!(outcome(&inside, "run", "foo"), "by name");
    }
    // But the file has no method of the object.
    let source = "def OBJ.own; end\ndef run; own; end\n";
    assert_eq!(outcome(source, "run", "own"), "member");
}
