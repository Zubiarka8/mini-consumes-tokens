//! Uses that name a member by its value, through the real parse -> SQLite ->
//! query pipeline: a call on a typed property is that class's method, and a
//! read of a constant, an enum case or a static property references it.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::{RelationHit, Resolution};
use mct_lang_php::PhpParser;

const CLASSES: &str = "<?php
namespace App;
class Invoice {
    const RATE = 21;
    public static $count = 0;
    public function format() { return self::RATE; }
}
class Receipt {
    const RATE = 10;
    public function format() { return 2; }
}
enum Status { case Paid; case Open; }
const LIMIT = 5;
define('APP_ROOT', __DIR__);
";

/// Indexes `CLASSES` beside `uses` and returns the hits on `symbol` written
/// in `Uses.php`, as (relation kind, line, resolution, target lines).
fn uses_of(test: &str, uses: &str, symbol: &str) -> Vec<(String, u32, Resolution, Vec<u32>)> {
    let root = std::env::temp_dir().join(format!("mct-php-values-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("Classes.php"), CLASSES).unwrap();
    std::fs::write(root.join("Uses.php"), uses).unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(PhpParser));
    let hits: Vec<RelationHit> = index.find_references(symbol).unwrap();
    std::fs::remove_dir_all(root).unwrap();
    let mut found: Vec<_> = hits
        .into_iter()
        .filter(|h| h.relative_path == "Uses.php")
        .map(|h| {
            let targets = h.candidates.iter().map(|c| c.line).collect();
            (h.kind.to_string(), h.line, h.resolution, targets)
        })
        .collect();
    found.sort_by_key(|h| h.1);
    found
}

fn resolved(kind: &str, line: u32, target: u32) -> (String, u32, Resolution, Vec<u32>) {
    (kind.to_string(), line, Resolution::Resolved, vec![target])
}

#[test]
fn a_call_on_a_typed_property_is_a_method_of_its_class() {
    let uses = "<?php
namespace App;
class Printer {
    private static Invoice $shared;
    private ?Receipt $receipt;
    public function __construct(private Invoice $invoice) {}
    public function a() { return $this->invoice->format(); }
    public function b() { return $this->receipt?->format(); }
    public function c() { return self::$shared->format(); }
    public function d() { return array_map(fn () => $this->invoice->format(), []); }
}
";
    assert_eq!(
        uses_of("property", uses, "format"),
        [
            resolved("calls", 7, 6),
            resolved("calls", 8, 10),
            resolved("calls", 9, 6),
            resolved("calls", 10, 6),
        ]
    );
}

#[test]
fn a_property_of_unproven_type_or_owner_proves_no_receiver() {
    let uses = "<?php
namespace App;
class Printer {
    private $untyped;
    private Invoice|Receipt $either;
    private Invoice $invoice;
    public function a() { return $this->untyped->format(); }
    public function b() { return $this->either->format(); }
    public function c($other) { return $other->invoice->format(); }
    public function d() {
        return new class { public $invoice; function e() { return $this->invoice->format(); } };
    }
}
";
    let hits = uses_of("unproven", uses, "format");
    assert_eq!(hits.len(), 4, "{hits:?}");
    for hit in hits {
        assert_ne!(hit.2, Resolution::Resolved, "{hit:?}");
    }
}

#[test]
fn a_typed_closure_parameter_proves_its_receiver() {
    let uses = "<?php
namespace App;
function run(Receipt $x, Invoice $kept) {
    each(function (Invoice $x) { return $x->format(); });
    each(fn (Invoice $x) => $x->format());
    each(fn () => $kept->format());
    each(fn ($kept) => $kept->format());
    return $x->format();
}
";
    let hits = uses_of("closure", uses, "format");
    assert_eq!(hits.len(), 5, "{hits:?}");
    assert_eq!(hits[0], resolved("calls", 4, 6));
    assert_eq!(hits[1], resolved("calls", 5, 6));
    assert_eq!(hits[2], resolved("calls", 6, 6));
    assert_ne!(
        hits[3].2,
        Resolution::Resolved,
        "a parameter hides the outer variable"
    );
    assert_eq!(hits[4], resolved("calls", 8, 10));
}

#[test]
fn a_class_constant_an_enum_case_and_a_static_property_are_referenced() {
    let uses = "<?php
namespace App;
function total() { return Invoice::RATE + Invoice::$count; }
function paid($s) { return $s === Status::Paid; }
function name() { return Invoice::class; }
";
    assert_eq!(
        uses_of("rate", uses, "RATE"),
        [resolved("references", 3, 4)]
    );
    assert_eq!(
        uses_of("count", uses, "count"),
        [resolved("references", 3, 5)]
    );
    assert_eq!(
        uses_of("case", uses, "Paid"),
        [resolved("references", 4, 12)]
    );
    assert_eq!(uses_of("class", uses, "class"), []);
}

#[test]
fn a_constant_read_by_name_is_referenced() {
    let uses = "<?php
namespace Other;
use const App\\LIMIT as MAX;
function a() { return MAX + \\App\\LIMIT; }
function b() { return APP_ROOT . \\APP_ROOT; }
";
    let limit: Vec<_> = uses_of("limit", uses, "LIMIT")
        .into_iter()
        .filter(|h| h.0 == "references")
        .collect();
    assert_eq!(
        limit,
        [resolved("references", 4, 13), resolved("references", 4, 13)]
    );
    assert_eq!(
        uses_of("define", uses, "APP_ROOT"),
        [resolved("references", 5, 14), resolved("references", 5, 14)]
    );
}

#[test]
fn a_name_that_is_not_a_constant_references_none() {
    let uses = "<?php
namespace App;
function a($o, $m) {
    f(LIMIT: 1);
    LIMIT();
    $x = $o->LIMIT . \"$m[LIMIT] $o->LIMIT\";
    if ($m) { die; }
    goto LIMIT;
    LIMIT:
    return new class { const LIMIT = 1; public $LIMIT; };
}
";
    let read: Vec<_> = uses_of("names", uses, "LIMIT")
        .into_iter()
        .filter(|h| h.0 != "calls")
        .collect();
    assert_eq!(read, []);
    assert_eq!(uses_of("die", uses, "die"), []);
    let braced = "<?php
namespace App;
function a($m) { return \"{$m[LIMIT]}\" . $m[LIMIT]; }
";
    assert_eq!(uses_of("braced", braced, "LIMIT").len(), 2);
}

/// Only the language's own magic constants are special (checked with PHP 8.4):
/// a project can declare any other name between double underscores.
#[test]
fn a_constant_named_like_a_magic_one_is_referenced() {
    let uses = "<?php
namespace App;
const __LIMIT__ = 1;
const __ = 2;
define('__ROOT__', 3);
function a() { return __LIMIT__ + \\App\\__LIMIT__; }
function b() { return __ROOT__ . \\__ROOT__ . __; }
";
    assert_eq!(
        uses_of("dunder", uses, "__LIMIT__"),
        [resolved("references", 6, 3), resolved("references", 6, 3)]
    );
    assert_eq!(
        uses_of("dunder_define", uses, "__ROOT__"),
        [resolved("references", 7, 5), resolved("references", 7, 5)]
    );
    assert_eq!(
        uses_of("dunder_bare", uses, "__"),
        [resolved("references", 7, 4)]
    );
}

#[test]
fn a_magic_constant_is_not_a_reference() {
    let names = [
        "__CLASS__",
        "__DIR__",
        "__FILE__",
        "__FUNCTION__",
        "__LINE__",
        "__METHOD__",
        "__NAMESPACE__",
        "__PROPERTY__",
        "__TRAIT__",
    ];
    for (i, name) in names.iter().enumerate() {
        for (case, written) in [(0, name.to_string()), (1, name.to_lowercase())] {
            let uses = format!("<?php\nfunction a() {{ return {written}; }}\n");
            assert_eq!(
                uses_of(&format!("magic{i}{case}"), &uses, &written),
                [],
                "{written}"
            );
        }
    }
}
