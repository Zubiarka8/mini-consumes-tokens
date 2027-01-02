# Parser checklists by feature and language

> **Verification status:** checked on 2026-11-04 with `mct-cli` (debug build, commit `bb5eb03`) against
> probe fixtures. `[?]` means the feature was not exercised in that check; it does not mean the feature is
> missing. The earlier record is the 2026-10-19 probe at commit `71ec6d0`.

> The marks and notes of the twelve source languages follow the scored lists in
> [symbol-coverage.md](../symbol-coverage.md) (synced 2026-11-15); that page is the one kept up to date. Rows
> of the markup languages are unchanged.

Primary language view. Each feature lists all 25 languages in the same order: a checkbox, or a named
not-applicable reason. Definitions are in [features.md](../features.md). Same data as
[by-language.md](by-language.md). Library features are tracked separately in
[by-feature-library.md](by-feature-library.md).

Marks:

- `[x]` done
- `[~]` partial: works only in some forms; the note says which
- `[ ]` not done
- `[?]` not verified

## Functions and methods

### FN01 Top-level function

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 17 | 0 | 0 | 0 | 8 |

- [x] Rust: `function`
- [x] Python: `async def` too
- [x] JS/TS: `function`
- — Java: no free functions
- [x] Kotlin: `function`
- — C#: methods only; local functions are FN02
- [x] C++: `p_helper`; namespace functions
- [x] Go: parent is the package
- [x] PHP: `function`
- [x] Lua: `function`
- — GDScript: GDScript files are classes and their top-level functions are methods.
- [x] Bash: `f() {}`
- [x] PowerShell: multi-line and one-line `function f { param(...) … }` both parse
- [x] C: function definition and prototype; `char *f()` and `int (*f(int))(int)` are named by their identifier
- [x] Objective-C: C function definitions and prototypes through the C walker
- [x] Swift: file-scope `func`
- [x] Ruby: file-scope `def`
- [x] Dart: top-level `function`
- [x] Solidity: free `function` at file scope
- [x] R: `name <- function(…)` at file scope is a `function`
- — HTML: HTML is markup; it has no top-level function
- — CSS: CSS is markup; it has no top-level function
- — XML: XML is markup; it has no top-level function
- — XAML: XAML is markup; it has no top-level function
- — Markdown: Markdown is markup; it has no top-level function

*Done when:* Free function at file or module top level, indexed as `function`.


### FN02 Nested function

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 6 | 6 | 1 | 0 | 12 |

- [x] Rust: nested function is indexed with the enclosing function as `parent`
- [~] Python: file skeleton shows `nested` indented, but the parser test confirms `parent` is `None`
- [~] JS/TS: nested function is indexed, but parser test confirms `parent` is `None`
- — Java: no nested named functions
- [~] Kotlin: local `inner` function is indexed without a parent association
- [~] C#: local function → `function`, parent not checked
- — C++: C++ has no nested named functions
- — Go: Go has no nested function
- [~] PHP: named `nestedNamed` function is indexed without a parent association
- [~] Lua: local `nested` function is indexed without a parent association
- — GDScript: Nested callable declarations use lambda syntax (FN03).
- [x] Bash: parent is the outer function
- [x] PowerShell: parent is the outer function
- — C: standard C has no nested functions
- — Objective-C: Objective-C has no nested functions
- [ ] Swift: nested functions are not symbols; their calls belong to the enclosing function
- [x] Ruby: a `def` inside a method is a `function` with that method as parent; its calls are its own (Ruby defines it on the class when the method runs)
- [x] Dart: a local function is a `function` with the function or method around it as parent; its calls are its own (`tests/nested_functions.rs`)
- — Solidity: Solidity has no nested functions
- [x] R: a function bound inside a function is a `function` with that function as parent; its calls are its own (`tests/nested_functions.rs`)
- — HTML: HTML is markup; it has no nested function
- — CSS: CSS is markup; it has no nested function
- — XML: XML is markup; it has no nested function
- — XAML: XAML is markup; it has no nested function
- — Markdown: Markdown is markup; it has no nested function

*Done when:* Named function inside another function, indexed as `function` with the outer function as parent.


### FN03 Lambda or closure assigned to a name

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 2 | 7 | 0 | 8 |

- [x] Rust: `let name = |..| ..` closure is a `function` owned by the enclosing function; closures not bound by a plain `let` are not indexed
- [ ] Python: `find_symbol("assigned_lambda")` returns no symbol
- [x] JS/TS: `const p_arrow = …` → `function`
- [ ] Java: lambda `r` has no symbol
- [ ] Kotlin: `val f = { … }` has no symbol
- [ ] C#: assigned lambda variable `f` has no symbol (MCT probe)
- [ ] C++: lambda `l` has no symbol
- [ ] Go: `f := func()` has no symbol
- [x] PHP: `$f = function` → `function`
- [x] Lua: `local p_lam = function`
- [x] GDScript: `var f := func(..)`, `const F = func(..)` and `f = func(..)` give a function owned by the enclosing scope. An anonymous lambda passed as an argument stays part of its callable.
- — Bash: Bash has no lambda or closure assigned to a name
- [~] PowerShell: top-level `$f = { … }` is a `variable`
- — C: C has no lambda or closure
- [ ] Objective-C: a block assigned to a variable is a variable, not a function
- [~] Swift: a closure bound to a file-scope or member name is a symbol; a local one is not
- [x] Ruby: `name = ->(x) {}`, `lambda {}`, `proc {}` and `Proc.new {}` are `function`s of the type, file or method they are bound in, with their parameters; a constant bound to one stays a `constant`
- [x] Dart: `final f = (x) => …` and `var f = (x) {…}` are `function`s of the type, file or function they are bound in, with their parameters in details (`tests/nested_functions.rs`, `tests/details.rs`)
- — Solidity: Solidity has no closures
- [x] R: `name <- function(…)` and `name <- \(x) …` are `function`s wherever bound, of the function around them inside one; an anonymous function passed as an argument keeps its calls with that function (`tests/nested_functions.rs`)
- — HTML: HTML is markup; it has no lambda or closure assigned to a name
- — CSS: CSS is markup; it has no lambda or closure assigned to a name
- — XML: XML is markup; it has no lambda or closure assigned to a name
- — XAML: XAML is markup; it has no lambda or closure assigned to a name
- — Markdown: Markdown is markup; it has no lambda or closure assigned to a name

*Done when:* `f = <lambda>` or `f := func…` gives a symbol, not only a `calls` relation.


### FN04 Method

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 17 | 0 | 1 | 0 | 7 |

- [x] Rust: parent is the impl type
- [x] Python: parent is the class
- [x] JS/TS: `p_m` as `method`
- [x] Java: `method`
- [x] Kotlin: extension `String.p_ext` → `method`
- [x] C#: methods as `method`
- [x] C++: out-of-line member has its class as parent
- [x] Go: pointer receiver as `method`
- [x] PHP: `method`
- [x] Lua: `M.p_mod` and `M:p_meth` as `method`
- [x] GDScript: Instance and static methods are owned by the script or inner class.
- — Bash: Bash has no method
- [ ] PowerShell: PowerShell classes produce no symbols (corpus test)
- — C: C has no methods; a function pointer in a struct is a field
- [x] Objective-C: method named by selector, parent is the class or protocol
- [x] Swift: functions in a class, struct, enum, actor, protocol or extension are methods of the type
- [x] Ruby: `def`, `def self.x`, `def` in `class << self`, `define_method`, `alias` and `alias_method` are methods of the type; a `def` in the block of `X = Struct.new` or `Class.new` is a method of `X`
- [x] Dart: members of a class, mixin, enum or extension are `method`s of it
- [x] Solidity: functions and modifiers of a contract, interface or library are `method`s
- [x] R: `methods = list(…)` of a reference class, R6 members and `setMethod` give `method`s of their class
- — HTML: HTML is markup; it has no method
- — CSS: CSS is markup; it has no method
- — XML: XML is markup; it has no method
- — XAML: XAML is markup; it has no method
- — Markdown: Markdown is markup; it has no method

*Done when:* Function declared in a class, struct, impl or table, indexed as `method` with its owner as parent.


### FN05 Constructor

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 11 | 1 | 2 | 0 | 11 |


- — Rust: no constructor keyword; `fn new` is a method
- [x] Python: `__init__`
- [x] JS/TS: `constructor` as `method`
- [x] Java: constructor as `method`
- [ ] Kotlin: secondary constructor has no symbol
- [x] C#: constructor `P_Base`
- [x] C++: constructor `P_Base` as `method`
- — Go: no constructor keyword; `NewX` is a function
- [x] PHP: `__construct`
- — Lua: no constructor keyword
- [x] GDScript: `_init` is a method.
- — Bash: Bash has no constructor
- [ ] PowerShell: PowerShell classes produce no symbols (corpus test)
- — C: C has no constructors
- — Objective-C: `init` is an ordinary method; there is no constructor syntax
- [x] Swift: `init` is a method named `init`
- [x] Ruby: `initialize` is a method named `initialize`
- [x] Dart: a constructor is a `method` named `Type`; `Type.name` is the member `name` of `Type` and answers to `Type.name` too; factory and `const` constructors included
- [x] Solidity: `constructor` is a `method` named `constructor`; `receive` and `fallback` likewise
- [~] R: `initialize` and R6 `initialize` are methods named `initialize`; S4 `new()` has no definition
- — HTML: HTML is markup; it has no constructor
- — CSS: CSS is markup; it has no constructor
- — XML: XML is markup; it has no constructor
- — XAML: XAML is markup; it has no constructor
- — Markdown: Markdown is markup; it has no constructor

*Done when:* Constructor indexed as `method`, named after the class or as a special name.


### FN06 Destructor / finalizer

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 6 | 0 | 0 | 0 | 19 |

- [x] Rust: `drop` is a `method` owned by `Widget`
- [x] Python: `__del__`
- — JS/TS: JS/TS has no destructor / finalizer
- — Java: Java has no destructor / finalizer
- — Kotlin: Kotlin has no destructor / finalizer
- [x] C#: `~P_Base`
- [x] C++: `~P_Base`
- — Go: Go has no destructor / finalizer
- [x] PHP: `__destruct`
- — Lua: Lua has no destructor / finalizer
- — GDScript: No destructor declaration. Engine lifecycle callbacks are methods.
- — Bash: Bash has no destructor / finalizer
- — PowerShell: PowerShell has no destructor / finalizer
- — C: C has no destructors
- — Objective-C: `dealloc` is an ordinary method; there is no destructor syntax
- [x] Swift: `deinit` is a method named `deinit`
- — Ruby: Ruby has no destructors
- — Dart: Dart has no destructors
- — Solidity: Solidity has no destructors
- — R: R has no destructors; R6 `finalize` is an ordinary method
- — HTML: HTML is markup; it has no destructor / finalizer
- — CSS: CSS is markup; it has no destructor / finalizer
- — XML: XML is markup; it has no destructor / finalizer
- — XAML: XAML is markup; it has no destructor / finalizer
- — Markdown: Markdown is markup; it has no destructor / finalizer

*Done when:* Destructor or finalizer indexed as `method`.


### FN07 Operator overload

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 9 | 0 | 0 | 1 | 15 |

- [x] Rust: `add` is a `method` owned by `Widget`
- [x] Python: `__add__`
- — JS/TS: JS/TS has no operator overload
- — Java: Java has no operator overload
- [x] Kotlin: `operator fun plus`
- [x] C#: `operator +`
- [x] C++: `operator+`
- — Go: Go has no operator overload
- — PHP: PHP has no operator overload
- [x] Lua: `Vec.__add = function(a, b)` → `method` of `Vec`
- — GDScript: No user-defined operator overload declarations.
- — Bash: Bash has no operator overload
- — PowerShell: PowerShell has no operator overload
- — C: C has no operator overloading
- — Objective-C: Objective-C has no operator overloading
- [?] Swift: not verified
- [x] Ruby: `def ==(o)` and other operator definitions are methods named by the operator
- [x] Dart: `operator ==` and other operators are `method`s named `operator <op>`
- — Solidity: Solidity has no operator overloading except `using for` operator bindings
- [x] R: infix operators defined as ``%+%`` <- function… are `function`s named without backticks
- — HTML: HTML is markup; it has no operator overload
- — CSS: CSS is markup; it has no operator overload
- — XML: XML is markup; it has no operator overload
- — XAML: XAML is markup; it has no operator overload
- — Markdown: Markdown is markup; it has no operator overload

*Done when:* Operator implementation indexed as `method`.


### FN08 Abstract / pure virtual method

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 13 | 0 | 0 | 0 | 12 |

- [x] Rust: required trait method is indexed as `method` in `ChildTrait`
- [x] Python: `@abstractmethod`
- [x] JS/TS: `abstract m(): T;` → `method` of the class, with its signature
- [x] Java: abstract `p_am`
- [x] Kotlin: `abstract fun p_am`
- [x] C#: `abstract P_Am`
- [x] C++: `= 0` method
- — Go: Go has no abstract / pure virtual method
- [x] PHP: abstract `p_am`
- — Lua: Lua has no abstract / pure virtual method
- [x] GDScript: Bodyless methods have declaration details marked abstract.
- — Bash: Bash has no abstract / pure virtual method
- — PowerShell: PowerShell has no abstract / pure virtual method
- — C: C has no abstract methods
- [x] Objective-C: a method declared in an `@protocol` is a `method` of the protocol
- [x] Swift: protocol requirements are methods of the protocol
- — Ruby: Ruby has no abstract or bodiless methods
- [x] Dart: an abstract signature (`void f();`, `int get x;`) is a `method`
- [x] Solidity: an interface function without a body is a `method`
- — R: R has no abstract methods
- — HTML: HTML is markup; it has no abstract / pure virtual method
- — CSS: CSS is markup; it has no abstract / pure virtual method
- — XML: XML is markup; it has no abstract / pure virtual method
- — XAML: XAML is markup; it has no abstract / pure virtual method
- — Markdown: Markdown is markup; it has no abstract / pure virtual method

*Done when:* Method without a body (abstract, pure virtual, interface) indexed as `method`.


### FN09 Property accessors (get/set)

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 6 | 3 | 1 | 1 | 14 |


- — Rust: Rust has no property accessors (get/set)
- [~] Python: getter and setter are two `p_val` rows
- [~] JS/TS: `get` and `set` are two rows
- — Java: getters are ordinary methods
- [x] Kotlin: one `field`
- [x] C#: property `P_Prop` as `field`
- — C++: C++ has no property accessors (get/set)
- — Go: Go has no property accessors (get/set)
- — PHP: PHP has no property accessors (get/set)
- — Lua: Lua has no property accessors (get/set)
- [x] GDScript: Accessor blocks and named getter/setter bindings share the property symbol.
- — Bash: Bash has no property accessors (get/set)
- [ ] PowerShell: PowerShell classes produce no symbols (corpus test)
- — C: C has no property accessors (get/set)
- [x] Objective-C: `@property` is one `field`; its accessors are synthesized
- [?] Swift: not verified
- [x] Ruby: `attr_accessor :a` gives one `field` row per name, not a getter and a setter
- [x] Dart: a getter and a setter are two `method` rows with the same name and parent
- — Solidity: Solidity has no accessor pairs; a `public` state variable is a field
- [~] R: R6 `active` bindings are methods; there are no getter and setter pairs
- — HTML: HTML is markup; it has no property accessors (get/set)
- — CSS: CSS is markup; it has no property accessors (get/set)
- — XML: XML is markup; it has no property accessors (get/set)
- — XAML: XAML is markup; it has no property accessors (get/set)
- — Markdown: Markdown is markup; it has no property accessors (get/set)

*Done when:* A getter and setter give one symbol, or two rows that are documented as the same property.


### FN10 Overloads kept apart

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 5 | 1 | 0 | 1 | 18 |


- — Rust: Rust has no overloads kept apart
- — Python: Python has no overloads kept apart
- [~] JS/TS: overload signatures dropped; implementation kept
- [x] Java: two `p_m` rows
- [x] Kotlin: two `p_ov` rows
- [x] C#: two `P_Ov` rows
- [x] C++: two overloads of `overloaded` are retained (MCT probe)
- — Go: Go has no overloads kept apart
- — PHP: PHP has no overloads kept apart
- — Lua: Lua has no overloads kept apart
- — GDScript: Methods cannot be overloaded by signature.
- — Bash: Bash has no overloads kept apart
- — PowerShell: PowerShell has no overloads kept apart
- — C: C has no overloads
- — Objective-C: selectors differ by their keyword parts, so there are no overloads
- [?] Swift: not verified
- — Ruby: Ruby has no overloading; a second `def` of a name replaces the first
- — Dart: Dart has no overloads
- [x] Solidity: overloads are separate rows with the same name and parent
- — R: R has no overloads; `setMethod` signatures give separate rows with different parents
- — HTML: HTML is markup; it has no overloads kept apart
- — CSS: CSS is markup; it has no overloads kept apart
- — XML: XML is markup; it has no overloads kept apart
- — XAML: XAML is markup; it has no overloads kept apart
- — Markdown: Markdown is markup; it has no overloads kept apart

*Done when:* Each overload is its own row with the same name and parent.


### FN11 Function assigned to a member

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 15 | 0 | 8 |


- [ ] Rust: `s.f = Box::new(|| …)` gives no symbol for the function; its calls belong to the function or file around it
- [ ] Python: `C.f = lambda: …` has no symbol and `self.f = lambda: …` is a `field`; the calls belong to the function or file around it
- [~] JS/TS: `X.prototype.f = function`, `this.f = …`, and outside functions `obj.f = …` and `{ f: function }` are `method`s; inside a function the last two stay part of it
- [ ] Java: `this.f = () -> …` gives no symbol for the function; its calls belong to the function or file around it
- [ ] Kotlin: `s.f = { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] C#: `s.F = () => …` gives no symbol for the function; its calls belong to the function or file around it
- [ ] C++: `s.f = [] { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] Go: `s.f = func() { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] PHP: `$o->f = function () { … }` gives no symbol for the function; its calls belong to the function or file around it
- [x] Lua: `T.f = function` and `{ f = function }` are `method`s of the table, with their own calls
- [ ] GDScript: `self.f = func(): …` gives no symbol for the function; its calls belong to the function or file around it
- — Bash: Bash has no objects
- [ ] PowerShell: `$o.f = { … }` gives no symbol for the function; its calls belong to the function or file around it
- — C: C has no closures
- [ ] Objective-C: `s.f = ^{ … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] Swift: `s.f = { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] Ruby: `o.f = -> { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] Dart: `s.f = () { … }` gives no symbol for the function; its calls belong to the function or file around it
- — Solidity: Solidity has no closures
- [ ] R: `o$f <- function() …` gives no symbol for the function; its calls belong to the function or file around it
- — HTML: HTML is markup; it has no function assigned to a member
- — CSS: CSS is markup; it has no function assigned to a member
- — XML: XML is markup; it has no function assigned to a member
- — XAML: XAML is markup; it has no function assigned to a member
- — Markdown: Markdown is markup; it has no function assigned to a member

*Done when:* Function or closure assigned to a member of an object, type or table (`x.f = <function>`) indexed as `method`, with its own calls.


### FN12 Test declared by a call

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 1 | 12 | 0 | 12 |


- — Rust: tests are `#[test]` functions
- — Python: tests are functions and methods
- [~] JS/TS: `test("adds", () => {})` and `it(…)`, with their modifiers, are a `function` `test adds`; not a callback passed by name or built by a wrapper, nor `Deno.test`, `QUnit.test` or `suite.test`
- [ ] Java: `dynamicTest("adds", () -> …)` declares no test; its calls belong to the function or file around it
- [ ] Kotlin: `test("adds") { … }` in a `FunSpec({ … })` declares no test, and the call inside it was not found
- — C#: tests are methods with an attribute
- [ ] C++: `TEST_CASE("adds") { … }` is a syntax error, so the file is rejected
- [ ] Go: `t.Run("adds", func…)` has no symbol; its calls belong to the `Test…` function around it
- [ ] PHP: `test('adds', function () { … })` declares no test; its calls belong to the function or file around it
- [ ] Lua: `it("adds", function() … end)` declares no test; its calls belong to the function or file around it
- — GDScript: tests are functions
- — Bash: Bash has no callbacks
- [ ] PowerShell: `It "adds" { … }` declares no test; its calls belong to the function or file around it
- — C: C has no closures
- [ ] Objective-C: `it(@"adds", ^{ … })` declares no test; its calls belong to the function or file around it
- [ ] Swift: `it("adds") { … }` declares no test; its calls belong to the function or file around it
- [ ] Ruby: `it "adds" do … end` declares no test; its calls belong to the function or file around it
- [ ] Dart: `test('adds', () { … })` declares no test; its calls belong to the function or file around it
- — Solidity: tests are functions
- [ ] R: `test_that("adds", { … })` declares no test; its calls belong to the function or file around it
- — HTML: HTML is markup; it has no test declared by a call
- — CSS: CSS is markup; it has no test declared by a call
- — XML: XML is markup; it has no test declared by a call
- — XAML: XAML is markup; it has no test declared by a call
- — Markdown: Markdown is markup; it has no test declared by a call

*Done when:* Call that takes a title and a callback (`test("adds", <function>)`) indexed as a `function` with its own calls, and reported by `find_tests`.


## Types and object-oriented programming

### TY01 Class

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 14 | 1 | 1 | 0 | 9 |


- — Rust: Rust has no class
- [x] Python: `class`
- [x] JS/TS: `class`
- [x] Java: `class`
- [x] Kotlin: `class`
- [x] C#: `class`
- [x] C++: `class`
- — Go: Go has no class
- [x] PHP: `class`
- [~] Lua: a file-level table becomes `class` once `T.__index = T` or `setmetatable({}, { __index = Base })` wires it; a nested table (`W.Widget.__index = W.Widget`) stays `module`
- [x] GDScript: Named and implicit script classes are indexed as classes.
- — Bash: Bash has no class
- [ ] PowerShell: PowerShell classes produce no symbols (corpus test)
- — C: C has no classes
- [x] Objective-C: `@interface` and `@implementation` give one `class`; an `@implementation` alone (a class private to a `.m` file) declares it
- [x] Swift: `class` and `actor` as `class`
- [x] Ruby: `class`
- [x] Dart: `class`, including `class A = B with C`
- [x] Solidity: `contract`
- [x] R: `setClass`, `setRefClass` and `R6Class` are `class`es
- — HTML: HTML is markup; it has no class
- — CSS: CSS is markup; it has no class
- — XML: XML is markup; it has no class
- — XAML: XAML is markup; it has no class
- — Markdown: Markdown is markup; it has no class

*Done when:* Class indexed as `class`.


### TY02 Abstract class

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 10 | 0 | 0 | 0 | 15 |


- — Rust: Rust has no abstract class
- [x] Python: abstract flag not stored
- [x] JS/TS: `abstract class` → `class`
- [x] Java: `abstract static class` → `class`
- [x] Kotlin: `abstract class` → `class`
- [x] C#: abstract class → `class`
- [x] C++: `class`
- — Go: Go has no abstract class
- [x] PHP: `abstract class` → `class`
- — Lua: Lua has no abstract class
- [x] GDScript: `@abstract` script classes are indexed as classes.
- — Bash: Bash has no abstract class
- — PowerShell: PowerShell has no abstract class
- — C: C has no abstract classes
- — Objective-C: Objective-C has no abstract classes
- — Swift: Swift has no abstract classes
- — Ruby: Ruby has no abstract classes
- [x] Dart: `abstract class` is a `class`
- [x] Solidity: `abstract contract` is a `class`
- — R: R has no abstract class declaration
- — HTML: HTML is markup; it has no abstract class
- — CSS: CSS is markup; it has no abstract class
- — XML: XML is markup; it has no abstract class
- — XAML: XAML is markup; it has no abstract class
- — Markdown: Markdown is markup; it has no abstract class

*Done when:* Abstract class indexed as `class` (the abstract flag is not stored).


### TY03 Struct

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 0 | 0 | 0 | 17 |

- [x] Rust: `struct`
- — Python: Python has no struct
- — JS/TS: JS/TS has no struct
- — Java: Java has no struct
- — Kotlin: Kotlin has no struct
- [x] C#: `struct`
- [x] C++: `struct`
- [x] Go: `struct`
- — PHP: PHP has no struct
- — Lua: Lua has no struct
- — GDScript: No struct declaration.
- — Bash: Bash has no struct
- — PowerShell: PowerShell has no struct
- [x] C: `struct` tag with a body; an untagged struct takes its `typedef` name
- [x] Objective-C: C `struct` through the C walker
- [x] Swift: `struct`
- — Ruby: Ruby has no struct keyword; `Struct.new` is TY10
- — Dart: Dart has no struct
- [x] Solidity: `struct`, with its members as `field`s
- — R: R has no struct
- — HTML: HTML is markup; it has no struct
- — CSS: CSS is markup; it has no struct
- — XML: XML is markup; it has no struct
- — XAML: XAML is markup; it has no struct
- — Markdown: Markdown is markup; it has no struct

*Done when:* Struct indexed as `struct`.


### TY04 Union

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 4 | 1 | 0 | 0 | 20 |

- [x] Rust: `union RawValue` is indexed as a `struct` with its fields
- — Python: Python has no union
- — JS/TS: JS/TS has no union
- — Java: Java has no union
- — Kotlin: Kotlin has no union
- [x] C#: `union` (C# 15) is indexed as a `struct` with its members; its cases are type references
- [~] C++: `P_U` indexed as `struct`
- — Go: Go has no union
- — PHP: PHP has no union
- — Lua: Lua has no union
- — GDScript: No union declaration.
- — Bash: Bash has no union
- — PowerShell: PowerShell has no union
- [x] C: `union` is indexed as `struct`, with its members
- [x] Objective-C: C `union`, indexed as `struct`
- — Swift: Swift has no unions
- — Ruby: Ruby has no unions
- — Dart: Dart has no unions
- — Solidity: Solidity has no unions
- — R: R has no unions
- — HTML: HTML is markup; it has no union
- — CSS: CSS is markup; it has no union
- — XML: XML is markup; it has no union
- — XAML: XAML is markup; it has no union
- — Markdown: Markdown is markup; it has no union

*Done when:* Union indexed as its own kind or as `struct`, with its members.


### TY05 Interface / protocol

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 9 | 0 | 0 | 0 | 16 |


- — Rust: traits are TY07
- — Python: `typing.Protocol` is a class (TY01)
- [x] JS/TS: `interface`
- [x] Java: `interface`
- [x] Kotlin: `interface`
- [x] C#: `interface`
- — C++: C++ has no interface / protocol
- [x] Go: `interface`
- [x] PHP: `interface`
- — Lua: Lua has no interface / protocol
- — GDScript: No interface declaration.
- — Bash: Bash has no interface / protocol
- — PowerShell: PowerShell has no interface / protocol
- — C: C has no interfaces
- [x] Objective-C: `@protocol` as `interface`
- [x] Swift: `protocol` as `interface`
- — Ruby: Ruby has no interfaces; modules are TY07
- — Dart: every Dart class is an interface; `interface class` is a `class` (TY01)
- [x] Solidity: `interface` as `interface`
- — R: R has no interface declaration
- — HTML: HTML is markup; it has no interface / protocol
- — CSS: CSS is markup; it has no interface / protocol
- — XML: XML is markup; it has no interface / protocol
- — XAML: XAML is markup; it has no interface / protocol
- — Markdown: Markdown is markup; it has no interface / protocol

*Done when:* Interface indexed as `interface`.


### TY06 Interface members

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 9 | 0 | 1 | 0 | 15 |

- [x] Rust: trait method as `method`
- — Python: Python has no interface members
- [ ] JS/TS: `P_Iface.p_im` has no symbol; only `Impl.p_im` is indexed
- [x] Java: `p_im` in interface
- [x] Kotlin: `fun p_im()` in interface
- [x] C#: methods as `method`
- — C++: C++ has no interface members
- [x] Go: `P_Im` in interface
- [x] PHP: interface method
- — Lua: Lua has no interface members
- — GDScript: No interface members.
- — Bash: Bash has no interface members
- — PowerShell: PowerShell has no interface members
- — C: C has no interface members
- [x] Objective-C: protocol methods and properties as `method` and `field`
- [x] Swift: protocol requirements as `method` and `field`
- — Ruby: Ruby has no interfaces
- — Dart: Dart has no separate interface declaration
- [x] Solidity: interface functions are `method`s of the interface
- — R: R has no interface members
- — HTML: HTML is markup; it has no interface members
- — CSS: CSS is markup; it has no interface members
- — XML: XML is markup; it has no interface members
- — XAML: XAML is markup; it has no interface members
- — Markdown: Markdown is markup; it has no interface members

*Done when:* Methods and properties inside an interface indexed as `method` or `field`.


### TY07 Trait / mixin

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 5 | 2 | 0 | 0 | 18 |

- [x] Rust: `trait`
- — Python: Python has no trait / mixin
- [~] JS/TS: mixin factory and method are indexed, but the method has no mixin owner
- — Java: Java has no trait / mixin
- — Kotlin: Kotlin has no trait / mixin
- — C#: C# has no trait / mixin
- — C++: C++ has no trait / mixin
- — Go: Go has no trait / mixin
- [x] PHP: `trait` with its methods
- — Lua: Lua has no trait / mixin
- — GDScript: No trait declaration.
- — Bash: Bash has no trait / mixin
- — PowerShell: PowerShell has no trait / mixin
- — C: C has no traits or mixins
- — Objective-C: Objective-C has no traits or mixins; categories are TY13
- — Swift: Swift has no traits or mixins; protocols are TY05
- [x] Ruby: `module` as `module`, the closest kind, with its methods as members
- [x] Dart: `mixin` as `trait`, with its members
- [x] Solidity: `library` as `class`, with its functions as members (`tests/uses.rs`)
- [~] R: S4 class unions (`setClassUnion`) are not recorded
- — HTML: HTML is markup; it has no trait / mixin
- — CSS: CSS is markup; it has no trait / mixin
- — XML: XML is markup; it has no trait / mixin
- — XAML: XAML is markup; it has no trait / mixin
- — Markdown: Markdown is markup; it has no trait / mixin

*Done when:* Trait or mixin indexed as `trait`, or as the closest kind, with its members.


### TY08 Enum

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 12 | 2 | 1 | 0 | 10 |

- [x] Rust: `enum`
- [~] Python: `Enum` subclass is a `class`
- [x] JS/TS: `enum`
- [x] Java: `enum`
- [~] Kotlin: `enum class` is a `class`
- [x] C#: `enum`
- [x] C++: `enum` and `enum class`
- — Go: Go has no enum
- [x] PHP: `enum`
- — Lua: Lua has no enum
- [x] GDScript: Named enums are indexed. An unnamed enum is not a symbol: its entries are constants of the class.
- — Bash: Bash has no enum
- [ ] PowerShell: PowerShell enum declarations produce no symbols (corpus test)
- [x] C: `enum` with a body; an untagged enum takes its `typedef` name
- [x] Objective-C: C `enum`
- [x] Swift: `enum`
- — Ruby: Ruby has no enum declaration
- [x] Dart: `enum`
- [x] Solidity: `enum`
- — R: R has no enum declaration
- — HTML: HTML is markup; it has no enum
- — CSS: CSS is markup; it has no enum
- — XML: XML is markup; it has no enum
- — XAML: XAML is markup; it has no enum
- — Markdown: Markdown is markup; it has no enum

*Done when:* Enum indexed as `enum`.


### TY09 Enum members

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 12 | 1 | 2 | 0 | 10 |

- [x] Rust: variants `Red` and `Green` are `constant` symbols owned by `Color`
- [~] Python: assignments in an `Enum` subclass are `field` rows of the class, not `constant`
- [ ] JS/TS: `find_symbol("Red")` returns no symbol
- [x] Java: enum constants as `field`
- [x] Kotlin: entries as `field`
- [x] C#: members as `constant`
- [x] C++: values as `constant`
- — Go: Go has no enum members
- [x] PHP: `case` as `field`
- — Lua: Lua has no enum members
- [x] GDScript: Enum entries are constants owned by their enum, or by the class for an unnamed enum.
- — Bash: Bash has no enum members
- [ ] PowerShell: PowerShell enum declarations produce no symbols (corpus test)
- [x] C: enumerators as `constant`, parent is the enum
- [x] Objective-C: enumerators as `constant`
- [x] Swift: enum cases as `constant`, each name in `case a, b` its own row
- — Ruby: Ruby has no enum declaration
- [x] Dart: enum values as `constant` of the enum
- [x] Solidity: enum values as `constant` of the enum
- — R: R has no enum declaration
- — HTML: HTML is markup; it has no enum members
- — CSS: CSS is markup; it has no enum members
- — XML: XML is markup; it has no enum members
- — XAML: XAML is markup; it has no enum members
- — Markdown: Markdown is markup; it has no enum members

*Done when:* Enum values indexed as `field` or `constant`.


### TY10 Record / data class

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 4 | 2 | 0 | 0 | 19 |


- — Rust: Rust has no record / data class
- [x] Python: `@dataclass` is a `class`; its annotated fields are `field`
- — JS/TS: JS/TS has no record / data class
- [x] Java: `record` is a `class`; each component is its implicit accessor `method`
- [x] Kotlin: `data class` → `class`; `val` parameter → `field`
- [~] C#: `record` is a `class`; `P_Comp` has no symbol
- — C++: C++ has no record / data class
- — Go: Go has no record / data class
- — PHP: PHP has no record / data class
- — Lua: Lua has no record / data class
- — GDScript: No dedicated record or data-class declaration.
- — Bash: Bash has no record / data class
- — PowerShell: PowerShell has no record / data class
- — C: C has no records or data classes
- — Objective-C: Objective-C has no records or data classes
- — Swift: Swift has no record type; a struct is TY03
- [x] Ruby: `Struct.new` and `Data.define` assigned to a constant are classes, with the members they are given as fields
- [~] Dart: an `extension type` is a `class` with its representation field; records are anonymous types and give no symbol
- — Solidity: Solidity has no record or data class
- — R: R has no record declaration; S4 classes are TY01
- — HTML: HTML is markup; it has no record / data class
- — CSS: CSS is markup; it has no record / data class
- — XML: XML is markup; it has no record / data class
- — XAML: XAML is markup; it has no record / data class
- — Markdown: Markdown is markup; it has no record / data class

*Done when:* Record or data class indexed as `class`, with its components as `field`.


### TY11 Nested / inner class

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 10 | 0 | 0 | 0 | 15 |


- — Rust: Rust has no nested / inner class
- [x] Python: parent is the outer class
- [x] JS/TS: `Inner` is indexed with `Outer` as parent
- [x] Java: static and inner
- [x] Kotlin: `P_Nested`, `P_In`
- [x] C#: parent is the outer class
- [x] C++: nested `P_Nested`
- — Go: Go has no nested / inner class
- — PHP: PHP has no nested class syntax; the [nested-class RFC was declined](https://wiki.php.net/rfc/short-and-inner-classes)
- — Lua: Lua has no nested / inner class
- [x] GDScript: Inner classes preserve their class parent.
- — Bash: Bash has no nested / inner class
- — PowerShell: PowerShell has no nested / inner class
- — C: C has no nested classes
- — Objective-C: Objective-C has no nested classes
- [x] Swift: a type declared in another's body has the outer type as parent
- [x] Ruby: a class declared in another has the outer type as parent
- — Dart: Dart has no nested classes
- [x] Solidity: a struct or enum declared in a contract has the contract as parent
- — R: R has no nested class declaration
- — HTML: HTML is markup; it has no nested / inner class
- — CSS: CSS is markup; it has no nested / inner class
- — XML: XML is markup; it has no nested / inner class
- — XAML: XAML is markup; it has no nested / inner class
- — Markdown: Markdown is markup; it has no nested / inner class

*Done when:* Class declared inside another, with the outer class as parent.


### TY12 Anonymous class

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 4 | 1 | 0 | 20 |


- — Rust: Rust has no anonymous class
- — Python: Python has no anonymous class
- [~] JS/TS: class expression: methods have no parent
- [~] Java: method inside a method → enclosing class; field initializer → no symbol
- [~] Kotlin: `object : P_Abs()` gives no class; its function has no parent
- [ ] C#: anonymous type `new { X = 1 }` has no symbol
- — C++: C++ has no anonymous class
- — Go: Go has no anonymous class
- [~] PHP: `new class {}` gives no class or member symbols, except an anonymous Laravel `Migration` (`up`/`down` as methods of the file module)
- — Lua: Lua has no anonymous class
- — GDScript: No anonymous class expression.
- — Bash: Bash has no anonymous class
- — PowerShell: PowerShell has no anonymous class
- — C: C has no anonymous classes
- — Objective-C: Objective-C has no anonymous classes
- — Swift: Swift has no anonymous classes
- — Ruby: Ruby has no anonymous class declaration
- — Dart: Dart has no anonymous classes
- — Solidity: Solidity has no anonymous contract
- — R: R has no anonymous class declaration
- — HTML: HTML is markup; it has no anonymous class
- — CSS: CSS is markup; it has no anonymous class
- — XML: XML is markup; it has no anonymous class
- — XAML: XAML is markup; it has no anonymous class
- — Markdown: Markdown is markup; it has no anonymous class

*Done when:* Anonymous class indexed with its members attached to it.


### TY13 Partial class

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 3 | 1 | 0 | 0 | 21 |


- — Rust: Rust has no partial class
- — Python: Python has no partial class
- — JS/TS: JS/TS has no partial class
- — Java: Java has no partial class
- — Kotlin: Kotlin has no partial class
- [x] C#: one row per declaration
- — C++: C++ has no partial class
- — Go: Go has no partial class
- — PHP: PHP has no partial class
- — Lua: Lua has no partial class
- — GDScript: No partial class declaration.
- — Bash: Bash has no partial class
- — PowerShell: PowerShell has no partial class
- — C: C has no partial classes
- [x] Objective-C: a category's methods are indexed under the class it extends, with no row of its own
- [~] Swift: an extension adds members to its type with the type as parent, but gets no row of its own
- [x] Ruby: reopening a class gives a row per `class` block; members keep the class as parent
- — Dart: Dart has no partial classes
- — Solidity: Solidity has no partial contract
- — R: R has no partial classes
- — HTML: HTML is markup; it has no partial class
- — CSS: CSS is markup; it has no partial class
- — XML: XML is markup; it has no partial class
- — XAML: XAML is markup; it has no partial class
- — Markdown: Markdown is markup; it has no partial class

*Done when:* Each declaration of a partial class gives a row; members keep the class as parent.


### TY14 Singleton / companion object

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 2 | 0 | 0 | 22 |


- — Rust: Rust has no singleton / companion object
- — Python: Python has no singleton / companion object
- — JS/TS: JS/TS has no singleton / companion object
- — Java: Java has no singleton / companion object
- [~] Kotlin: `companion object` has no symbol; `P_COMP` is a `field` of the outer class
- — C#: C# has no singleton / companion object
- — C++: C++ has no singleton / companion object
- — Go: Go has no singleton / companion object
- — PHP: PHP has no singleton / companion object
- — Lua: Lua has no singleton / companion object
- [x] GDScript: Autoloads from `project.godot` are indexed and extend their script's class, so `GameState.f()` resolves to the script's method. An autoload whose script declares another `class_name` does not reach its members. Names resolve inside the nearest `project.godot`.
- — Bash: Bash has no singleton / companion object
- — PowerShell: PowerShell has no singleton / companion object
- — C: C has no singleton or companion object
- — Objective-C: Objective-C has no singleton or companion object syntax
- — Swift: Swift has no companion object syntax
- [~] Ruby: methods of `class << self` keep the enclosing type as parent; the singleton class gets no row
- — Dart: Dart has no singleton or companion declaration
- — Solidity: Solidity has no singleton declaration
- — R: R has no singleton declaration
- — HTML: HTML is markup; it has no singleton / companion object
- — CSS: CSS is markup; it has no singleton / companion object
- — XML: XML is markup; it has no singleton / companion object
- — XAML: XAML is markup; it has no singleton / companion object
- — Markdown: Markdown is markup; it has no singleton / companion object

*Done when:* Singleton or companion object indexed, with its members under it.


### TY15 Type alias

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 11 | 1 | 0 | 0 | 13 |

- [x] Rust: `type` alias
- [x] Python: PEP 695 `type X = …`
- [x] JS/TS: `type` alias
- — Java: Java has no type alias
- [x] Kotlin: `typealias` is a `type_alias`
- [~] C#: `delegate` → `type_alias`; `using` alias emits imports
- [x] C++: `using` and `typedef`
- [x] Go: both alias forms
- — PHP: PHP has no type alias
- — Lua: Lua has no type alias
- — GDScript: No type alias declaration. Preloaded scripts are constants.
- — Bash: Bash has no type alias
- — PowerShell: PowerShell has no type alias
- [x] C: each `typedef` name is a `type_alias`
- [x] Objective-C: `typedef` as `type_alias`
- [x] Swift: `typealias` as `type_alias`
- — Ruby: Ruby has no type aliases
- [x] Dart: `typedef` as `type_alias`
- [x] Solidity: `type T is uint256` as `type_alias`
- — R: R has no type aliases
- — HTML: HTML is markup; it has no type alias
- — CSS: CSS is markup; it has no type alias
- — XML: XML is markup; it has no type alias
- — XAML: XAML is markup; it has no type alias
- — Markdown: Markdown is markup; it has no type alias

*Done when:* Alias indexed as `type_alias`.


### TY16 Module / namespace / package

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 17 | 3 | 0 | 0 | 5 |

- [x] Rust: file module plus `mod` blocks
- [x] Python: file `module`
- [x] JS/TS: file module plus `namespace`
- [~] Java: `package` has no symbol
- [x] Kotlin: `package` module
- [x] C#: `namespace P.Ns` → `module`
- [x] C++: `namespace pns` → `module`
- [~] Go: package `module` and file module; same name only when the file is named after the package
- [~] PHP: `namespace` is not a symbol
- [x] Lua: file `module` and table `module`
- [x] GDScript: A module identifies each script file.
- [x] Bash: file `module`
- [x] PowerShell: file `module`
- [x] C: file `module`; C has no namespaces
- [x] Objective-C: file `module`
- [x] Swift: file `module`
- [x] Ruby: file `module`, plus `module` blocks
- [x] Dart: file `module` row
- [x] Solidity: file `module` row
- [x] R: file `module` row
- — HTML: HTML is markup; it has no module / namespace / package
- — CSS: CSS is markup; it has no module / namespace / package
- — XML: XML is markup; it has no module / namespace / package
- — XAML: XAML is markup; it has no module / namespace / package
- — Markdown: Markdown is markup; it has no module / namespace / package

*Done when:* File-level `module` row, plus namespace or package blocks where the language has them.


## Fields, constants and variables

### DA01 Field / instance attribute

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 17 | 1 | 1 | 0 | 6 |

- [x] Rust: `Widget.inner` and `Widget.value` are `field` symbols; tuple fields are named `0`, `1`
- [~] Python: class-body assignments, annotations and `self.x = …` in a method are `field`; `__slots__` has no symbol
- [x] JS/TS: `#p_priv` and `static` fields
- [x] Java: `field`
- [x] Kotlin: `var p_prop`
- [x] C#: fields, properties and events as `field`
- [x] C++: `p_field` and union members
- [x] Go: each named struct field is a `field` of the struct
- [x] PHP: property `$prop`
- [x] Lua: a file-level `M.x = …` and the first `self.x = …` in a colon method `T:m()` → `field` of `M` / `T`
- [x] GDScript: Regular, exported, onready and static member variables are fields. Signals also use field symbols.
- — Bash: Bash has no field / instance attribute
- [ ] PowerShell: class declarations and properties are not indexed (corpus test)
- [x] C: struct and union members as `field`, parent is the struct
- [x] Objective-C: `@property` and instance variables as `field` of the class
- [x] Swift: stored properties as `field` of the type
- [x] Ruby: `attr_*`, `@x` and `@@x` set by `=`, `||=` or multiple assignment as `field` of the type; the `@x ||=` cache of a method `x` has no row of its own
- [x] Dart: `Type a, b;` and `static const k = 1;` in a type as `field`
- [x] Solidity: state variables as `field` of the contract
- [x] R: S4 slots, reference-class `fields` and R6 non-function members are `field`s
- — HTML: HTML is markup; it has no field / instance attribute
- — CSS: CSS is markup; it has no field / instance attribute
- — XML: XML is markup; it has no field / instance attribute
- — XAML: XAML is markup; it has no field / instance attribute
- — Markdown: Markdown is markup; it has no field / instance attribute

*Done when:* Instance or class field indexed as `field`.


### DA02 Constructor-promoted field

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 3 | 1 | 1 | 0 | 20 |


- — Rust: Rust has no constructor-promoted field
- — Python: Python has no constructor-promoted field
- [x] JS/TS: `constructor(private x)` / `readonly x` → `field`
- — Java: Java has no constructor-promoted field
- [x] Kotlin: `val p_promo` → `field`
- [ ] C#: record positional parameter has no symbol
- — C++: C++ has no constructor-promoted field
- — Go: Go has no constructor-promoted field
- [x] PHP: promoted parameter → `field`
- — Lua: Lua has no constructor-promoted field
- — GDScript: Constructor parameters do not declare fields.
- — Bash: Bash has no constructor-promoted field
- — PowerShell: PowerShell has no constructor-promoted field
- — C: C has no constructor-promoted fields
- — Objective-C: Objective-C has no constructor-promoted fields
- — Swift: Swift has no constructor-promoted fields
- — Ruby: Ruby has no constructor-promoted fields
- [~] Dart: the representation field of an `extension type` is a `field`; `this.x` parameters are not (the field is declared separately and indexed)
- — Solidity: Solidity has no constructor-promoted fields
- — R: R has no constructor-promoted fields
- — HTML: HTML is markup; it has no constructor-promoted field
- — CSS: CSS is markup; it has no constructor-promoted field
- — XML: XML is markup; it has no constructor-promoted field
- — XAML: XAML is markup; it has no constructor-promoted field
- — Markdown: Markdown is markup; it has no constructor-promoted field

*Done when:* Constructor parameter that becomes a field (`val`/`var`, `public x`) indexed as `field`.


### DA03 Constant (module or global)

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 14 | 3 | 0 | 0 | 8 |

- [x] Rust: `const` → `constant`
- [x] Python: `X: Final = 1` is `constant`; an unannotated `UPPER = 1` is `variable`, since Python has no constant syntax
- [x] JS/TS: module-level `const X = 1` → `constant`
- [~] Java: `static final` is a `field`
- [~] Kotlin: top-level `const val` is a `constant`; inside a companion or object it is a `field`
- [~] C#: `const` is a `field`
- [x] C++: `const int P_CONST` → `constant`
- [x] Go: package-level `const` → `constant`
- [x] PHP: `const` top-level and in classes
- — Lua: no `const` keyword
- [x] GDScript: Constants are indexed under their script, class or callable.
- [x] Bash: `readonly X=…` and `declare -r X=…` → `constant`
- — PowerShell: PowerShell has no constant (module or global)
- [x] C: enumerators and object-like `#define` as `constant`
- [x] Objective-C: enumerators and object-like `#define` as `constant`
- [x] Swift: file-scope `let` as `constant`
- [x] Ruby: `NAME = value`, `NAME ||= value`, `A, B = …` and `Type::NAME = value` as `constant`
- [x] Dart: top-level `const` and `final` as `constant`
- [x] Solidity: `constant` and `immutable` state variables and file-level `constant`s as `constant`
- — R: R has no constants
- — HTML: HTML is markup; it has no constant (module or global)
- — CSS: CSS is markup; it has no constant (module or global)
- — XML: XML is markup; it has no constant (module or global)
- — XAML: XAML is markup; it has no constant (module or global)
- — Markdown: Markdown is markup; it has no constant (module or global)

*Done when:* Constant indexed as `constant`.


### DA04 Global / module-level variable

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 15 | 0 | 1 | 0 | 9 |

- [x] Rust: `static` and `static mut` are `variable`; `const` stays `constant`
- [x] Python: module assignments are `variable`
- [x] JS/TS: module-level `let`/`var` → `variable`
- — Java: Java has no global / module-level variable
- [x] Kotlin: top-level `val`/`var` is a `variable`, each name of `val (a, b) = …` too; an extension property `val T.p` is a `field` of `T`
- — C#: C# has no global / module-level variable
- [x] C++: `p_global` → `variable`
- [x] Go: package-level `var` → `variable`
- [ ] PHP: `$p_glob = …` has no symbol
- [x] Lua: globals and top-level `local` → `variable`, `<const>` → `constant`
- — GDScript: Script-level variables are fields.
- [x] Bash: `P_GLOBAL` → `variable`
- [x] PowerShell: scope prefixes stripped
- [x] C: file-scope variable, also `extern` and `static`; a function-pointer variable is a variable
- [x] Objective-C: file-scope C variable
- [x] Swift: file-scope `var` as `variable`
- [x] Ruby: `$name = value` as `variable`
- [x] Dart: other top-level variables as `variable`
- — Solidity: Solidity has no module-level mutable variables
- [x] R: file-scope bindings that are not functions or classes are `variable`s
- — HTML: HTML is markup; it has no global / module-level variable
- — CSS: CSS is markup; it has no global / module-level variable
- — XML: XML is markup; it has no global / module-level variable
- — XAML: XAML is markup; it has no global / module-level variable
- — Markdown: Markdown is markup; it has no global / module-level variable

*Done when:* Module-level or global variable indexed as `variable`.


### DA05 Local variable

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 0 | 12 | 0 | 5 |

- [x] Rust: `local_value` is a `variable` owned by its function, like the bindings of `for`, `if let`, `while let` and `match` arms
- [ ] Python: `find_symbol("local_value")` returns no symbol
- [x] JS/TS: `let`, `const` and `var` inside a function are `variable`s of it; not a `catch` parameter
- [ ] Java: lambda local not indexed
- [ ] Kotlin: `find_symbol(local)` returns no symbol
- [ ] C#: `find_symbol(local)` returns no symbol
- [ ] C++: `auto l` not indexed
- [ ] Go: `find_symbol(local)` returns no symbol
- [ ] PHP: `find_symbol(local)` returns no symbol
- [x] Lua: `find_symbol(local_value)` returns a variable under `method`
- [x] GDScript: Local declarations, loop variables and match bindings are variables.
- [ ] Bash: `local` is not indexed (by design)
- [ ] PowerShell: corpus test confirms function-local assignments are not indexed
- [ ] C: local variables are not symbols
- [ ] Objective-C: local variables are not symbols
- [ ] Swift: local variables are not symbols
- [x] Ruby: assignments, multiple assignment, `+=`, `for`, block, `rescue => e` and pattern variables are `variable`s of their method; file-scope locals are not symbols
- [x] Dart: `var`, `final`, typed declarations (several per line), `for` and `for-in` variables are `variable`s of their callable (`tests/local_variables.rs`)
- [x] Solidity: declarations, each named slot of a tuple declaration, `for` variables, named return values, the variables of `try … returns (…)` and `catch (…)` and what an `assembly` block binds are `variable`s of their callable (`tests/local_variables.rs`, `tests/uses.rs`)
- [x] R: `<-`, `=` and `->` bindings and `for` variables are `variable`s of their function; `<<-` binds in an enclosing scope and is not a local (`tests/local_variables.rs`)
- — HTML: HTML is markup; it has no local variable
- — CSS: CSS is markup; it has no local variable
- — XML: XML is markup; it has no local variable
- — XAML: XAML is markup; it has no local variable
- — Markdown: Markdown is markup; it has no local variable

*Done when:* Variable inside a function indexed as a symbol.


### DA06 Parameter

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 6 | 1 | 12 | 0 | 6 |

- [x] Rust: `input` is a `variable` owned by its function
- [ ] Python: `find_symbol("argument")` returns no symbol
- [~] JS/TS: a parameter is a `variable` of its function or method; not a destructured one, nor one of a callback without a symbol
- [ ] Java: parameter not indexed
- [ ] Kotlin: `find_symbol(input)` returns no symbol
- [ ] C#: `find_symbol(input)` returns no symbol
- [ ] C++: `find_symbol(input)` returns no symbol
- [ ] Go: `find_symbol(input)` returns no symbol
- [ ] PHP: `find_symbol(input)` returns no symbol
- [ ] Lua: `find_symbol(input)` returns no symbol
- [x] GDScript: Callable, signal and setter parameters are indexed.
- — Bash: Bash has no parameter
- [ ] PowerShell: no parameter symbol was found in the parser corpus
- [ ] C: parameters are not symbols
- [ ] Objective-C: parameters are not symbols
- [ ] Swift: parameters are not symbols
- [x] Ruby: `a`, `b = 1`, `*rest`, `k:`, `k: 1`, `**opts` and `&blk` are `variable`s of their method; their kinds and defaults are in the method's details
- [x] Dart: positional, optional `[…]`, named `{…}` and `this.x` parameters are `variable`s of their callable; type, kind and default are in its details (`tests/details.rs`)
- [x] Solidity: parameters of functions, modifiers, constructors and `fallback`/`receive` are `variable`s of them; type and data location are in the details, with the `returns (…)` type (`tests/details.rs`)
- [x] R: parameters of functions and methods are `variable`s of them; defaults and `...` (variadic) are in the details (`tests/details.rs`)
- — HTML: HTML is markup; it has no parameter
- — CSS: CSS is markup; it has no parameter
- — XML: XML is markup; it has no parameter
- — XAML: XAML is markup; it has no parameter
- — Markdown: Markdown is markup; it has no parameter

*Done when:* Function parameter indexed as a symbol.


### DA07 Macro / preprocessor define

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 4 | 0 | 0 | 0 | 21 |

- [x] Rust: `macro_rules! audit_macro` is a `function`; there is no macro kind
- — Python: Python has no macro / preprocessor define
- — JS/TS: JS/TS has no macro / preprocessor define
- — Java: Java has no macro / preprocessor define
- — Kotlin: Kotlin has no macro / preprocessor define
- — C#: C# has no macro / preprocessor define
- [x] C++: `#define P_MACRO` → `constant`, `#define P_FN(x)` → `function`
- — Go: Go has no macro / preprocessor define
- — PHP: `define()` stays a call by decision
- — Lua: Lua has no macro / preprocessor define
- — GDScript: No macro or preprocessor declarations.
- — Bash: Bash has no macro / preprocessor define
- — PowerShell: PowerShell has no macro / preprocessor define
- [x] C: `#define NAME` as `constant`, `#define NAME(x)` as `function`
- [x] Objective-C: `#define` as `constant`, function-like as `function`
- — Swift: Swift has no macro definitions the parser sees
- — Ruby: Ruby has no macro definitions
- — Dart: Dart has no macros or preprocessor
- — Solidity: Solidity has no macros
- — R: R has no macros
- — HTML: HTML is markup; it has no macro / preprocessor define
- — CSS: CSS is markup; it has no macro / preprocessor define
- — XML: XML is markup; it has no macro / preprocessor define
- — XAML: XAML is markup; it has no macro / preprocessor define
- — Markdown: Markdown is markup; it has no macro / preprocessor define

*Done when:* `#define` or `macro_rules!` indexed as a symbol.


## Relations

### RE01 Calls

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 20 | 0 | 0 | 0 | 5 |

- [x] Rust: `find_calls(top_level)` returns the call to `nested`
- [x] Python: `caller` → `p_top`
- [x] JS/TS: `p_m2` → `p_m`
- [x] Java: `p_use` → `p_m`
- [x] Kotlin: `useIt` calls `mx`
- [x] C#: `Go` → `P_HelperFn`; `P_Use` → `P_M`
- [x] C++: `p_use` → `p_helper`
- [x] Go: `main.go` calls `lib.P_Helper`
- [x] PHP: `p_am` → `__construct`
- [x] Lua: `p_top` → `p_local`, `p_mod`
- [x] GDScript: Local, typed, `:=`-inferred, self, super, inherited bare and preloaded-script calls carry evidence. A PascalCase receiver (a `class_name` global, an autoload or an engine class) is the call's qualifier. Untyped values stay ambiguous.
- [x] Bash: `p_top` → `p_helper`
- [x] PowerShell: `p_top` → `p_helper`
- [x] C: call by name; `obj.f()` and `p->f()` record `f`
- [x] Objective-C: message `[o sel:a other:b]` calls `sel:other:`; a C call calls its name
- [x] Swift: `f(x)` calls `f`, `a.b(x)` calls `b`
- [x] Ruby: `f(x)`, `a.f(x)`, `map(&:f)` and a bare `f` that no local binds call `f`; default values are included. `a.f = x` calls `f`, not `f=`
- [x] Dart: `f(x)`, `f<T>(x)`, `a.f(x)`, `a?.f()` and cascade sections `a..f()` call `f`; `T.f()` calls `f` of `T`; the initializer of a top-level variable is that variable's (`tests/names.rs`)
- [x] Solidity: `f(x)`, `a.f(x)`, `a.f{value: v}(x)` and header modifiers call their name (`tests/uses.rs`)
- [x] R: `f(x)`, `pkg::f(x)`, `obj$f(x)` and pipe stages call `f`
- — HTML: HTML is markup; it has no calls
- — CSS: CSS is markup; it has no calls
- — XML: XML is markup; it has no calls
- — XAML: XAML is markup; it has no calls
- — Markdown: Markdown is markup; it has no calls

*Done when:* Call from one symbol to another, as a `calls` relation.


### RE02 Constructor call

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 12 | 2 | 0 | 0 | 11 |


- — Rust: `Foo::new()` is a plain call (RE01)
- [x] Python: `Child(1)` gives `calls Child`
- [x] JS/TS: `new P_Base(1)` → `calls P_Base`
- [x] Java: `new P_Box(1)` → `calls P_Box`
- [x] Kotlin: `P_Sub()` and `P_Sub(1)` each produce a call relation
- [~] C#: `new Outer()` resolves ambiguously to the class and constructor
- [~] C++: `new P_Sub()` gives no relation; `X()` form not exercised
- [x] Go: composite literal `T{}` gives `references T`
- [x] PHP: `new Box()` produces `calls Box` (MCT probe)
- — Lua: Lua has no constructor call
- [x] GDScript: `X.new()` calls `_init` of X, also through a preload constant. A computed constructor is unresolved.
- — Bash: Bash has no constructor call
- — PowerShell: PowerShell has no constructor call
- — C: C has no constructors
- — Objective-C: `[[A alloc] init]` is two messages (RE01)
- [x] Swift: `Type(...)` calls the type name
- [x] Ruby: `Foo.new` calls `Foo`
- [x] Dart: `new T()`, `const T()`, `T()` and `T<A>()` call `T`; `T.name()`, `: this.name()`, a redirecting factory and an enum entry `a.name()` call `name` of `T` (`tests/names.rs`)
- [x] Solidity: `new T(…)` and `new T{value: v}(…)` call `T`; `new T[](n)` calls nothing (`tests/uses.rs`)
- [x] R: `Cls$new(…)`, `pkg::Cls$new(…)` and `new("Cls", …)` call `Cls` (`tests/nested_functions.rs`, `tests/inheritance.rs`)
- — HTML: HTML is markup; it has no constructor call
- — CSS: CSS is markup; it has no constructor call
- — XML: XML is markup; it has no constructor call
- — XAML: XAML is markup; it has no constructor call
- — Markdown: Markdown is markup; it has no constructor call

*Done when:* `new X()` or `X()` gives `calls X`.


### RE03 Super / base constructor call

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 10 | 3 | 0 | 0 | 12 |


- — Rust: Rust has no super / base constructor call
- [x] Python: `super().__init__()` → `calls super`, `calls __init__`
- [x] JS/TS: `super(…)` gives `calls Base` for the base a class declaration names; none for a mixin call or inside a class expression
- [x] Java: `this(…)` and `super(…)` give `calls` restricted to a constructor declared in the enclosing class or its superclass; `super()` without `extends` (`Object`) or on a JDK-imported superclass is external
- [~] Kotlin: `: Base(4)` in a class or object header, and `constructor(…) : super(…)` when the header names one supertype without `()`, give `calls Base` from the class (a constructor is no symbol), restricted to a class; `super()` with no supertype is external (`Any`). None for `this(…)` (the class calling itself) or for `super(…)` with several supertypes
- [x] C#: `: this(…)` and `: base(…)` give `calls` restricted to a constructor declared in the enclosing type or in the base list's first entry; `: base()` with no base list (`object`) is external
- [~] C++: `P_Sub() : P_Base()` gives `calls P_Base` when the class and its base are defined in the same file
- — Go: Go has no super / base constructor call
- [x] PHP: `parent::__construct()` → `calls __construct`
- — Lua: Lua has no super / base constructor call
- [x] GDScript: An explicit super() in _init links to the base constructor.
- — Bash: Bash has no super / base constructor call
- — PowerShell: PowerShell has no super / base constructor call
- — C: C has no base constructor call
- — Objective-C: `[super init]` is a message (RE01)
- [~] Swift: `super.init()` records a call to `init`, not to the base type
- [x] Ruby: `super` and `super(…)` give `calls super`
- [x] Dart: `: super(…)` initializers give `calls super`; `super.m()` calls `m` (`tests/nested_functions.rs`)
- [x] Solidity: a base constructor run from a constructor header (`Base(o)`) or an `is Base(x)` list calls `Base`; `super.f()` calls `f` (`tests/inheritance.rs`)
- [x] R: `callSuper(…)` calls `super`; `super$f()` calls `f` (`tests/inheritance.rs`)
- — HTML: HTML is markup; it has no super / base constructor call
- — CSS: CSS is markup; it has no super / base constructor call
- — XML: XML is markup; it has no super / base constructor call
- — XAML: XAML is markup; it has no super / base constructor call
- — Markdown: Markdown is markup; it has no super / base constructor call

*Done when:* `super()`, `parent::__construct()` or a base initializer gives a call to the base constructor.


### RE04 Imports

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 19 | 1 | 0 | 0 | 5 |

- [x] Rust: `use lib::p_helper` → `imports`
- [x] Python: `from sibling import imported` → `imports`
- [x] JS/TS: `import` and `require` → `imports`; a relative path keeps its whole repository path, and a URL is external
- [x] Java: `import java.util.List` → `imports`
- [~] Kotlin: alias `as mx` also appears as an external import
- [x] C#: `using System;` appears as an import relation (MCT probe)
- [x] C++: `#include` → `imports`
- [x] Go: `import "lib"` → edge
- [x] PHP: `require_once 'lib.php'` → `imports`
- [x] Lua: `require("lib")` → edge
- [x] GDScript: Literal `preload`/`load` paths, `extends "x.gd"`, `.tscn`/`.tres` `ext_resource` lines and `project.godot` autoloads and main scene import the file. A `uid://` finds the scene or resource that declares it; a script's uid stays unresolved. A computed path is skipped.
- [x] Bash: `source` → edge
- [x] PowerShell: dot-sourcing → edge
- [x] C: `#include "a.h"` and `<a.h>` give `imports` with the path as written
- [x] Objective-C: `#import` and `#include` give `imports` with the path as written
- [x] Swift: `import` gives `imports` with the module path as written
- [x] Ruby: `require`, `require_relative`, `load` and `autoload` with a literal path give `imports` of the required file's module (`'lib/cart'` imports `cart`)
- [x] Dart: `import`, `export` and `part` give `imports` of the module: a relative URI resolves to its file, `package:p/a/b.dart` names `b` under `a`, `dart:x` is external (`tests/depgraph.rs`)
- [x] Solidity: `import` gives `imports` of the file, and `references` to each name of `import {A as B}`, where `B` means `A` (`tests/uses.rs`)
- [x] R: `library`, `require`, `requireNamespace`, `loadNamespace` and `source` give `imports`
- — HTML: HTML is markup; it has no imports
- — CSS: CSS is markup; it has no imports
- — XML: XML is markup; it has no imports
- — XAML: XAML is markup; it has no imports
- — Markdown: Markdown is markup; it has no imports

*Done when:* Import, include or require gives an `imports` relation for the module and each name.


### RE05 Class extends class

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 13 | 2 | 1 | 0 | 9 |


- — Rust: Rust has no class extends class
- [x] Python: `Child` extends `Base`
- [x] JS/TS: `P_Sub` extends `P_Base`
- [x] Java: `extends P_Base` (ambiguous: same-name file module)
- [x] Kotlin: `P_Sub` extends `P_Base`
- [~] C#: heuristic; ambiguous when a constructor shares the class name
- [x] C++: every base, any access, as `extends`
- — Go: Go has no class extends class
- [x] PHP: `P_Sub` extends `P_Base`
- [x] Lua: `Child` extends `Base` via `setmetatable` (MCT probe)
- [x] GDScript: A named base links to its class. `extends "x.gd"` links to the script's class and imports the file; members are not inherited through it when that script declares `class_name`.
- — Bash: Bash has no class extends class
- [ ] PowerShell: PowerShell classes produce no symbols (corpus test)
- — C: C has no class inheritance
- [x] Objective-C: `@interface A : B` gives `extends B`
- [~] Swift: a superclass is recorded as `implements`: the syntax does not tell it from a protocol
- [x] Ruby: `class A < B`, `class A < B[7.0]` and `A = Class.new(B)` give `extends B`
- [x] Dart: `extends` gives `extends`
- [x] Solidity: `contract A is B` gives `extends B`
- [x] R: `contains` and R6 `inherit` give `extends`
- — HTML: HTML is markup; it has no class extends class
- — CSS: CSS is markup; it has no class extends class
- — XML: XML is markup; it has no class extends class
- — XAML: XAML is markup; it has no class extends class
- — Markdown: Markdown is markup; it has no class extends class

*Done when:* Base class gives `extends`.


### RE06 Implements interface / trait

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 7 | 4 | 2 | 0 | 12 |

- [~] Rust: `impl Trait for T` → `implements`, but owned by the file module, not by `T`
- — Python: no `implements`; abstract bases use `extends`
- [x] JS/TS: `P_Sub` implements `P_Iface`
- [x] Java: `implements P_Iface` (ambiguous: same-name file module)
- [x] Kotlin: `P_Sub` implements `P_Iface`
- [~] C#: heuristic: `IP_Iface` → `implements`
- — C++: a base class is `extends`
- [ ] Go: structural; no relation
- [x] PHP: `implements` for interface and trait
- — Lua: Lua has no implements interface / trait
- — GDScript: No interface or trait implementation syntax.
- — Bash: Bash has no implements interface / trait
- — PowerShell: PowerShell has no implements interface / trait
- — C: C has no interfaces to implement
- [x] Objective-C: `@interface A : B <P>` gives `implements P`
- [~] Swift: conformances give `implements`, owned by the type or by the extended type for an extension
- [x] Ruby: `include`, `extend` and `prepend` give `implements`
- [x] Dart: `with` and `implements` give `implements`
- [~] Solidity: `is` gives `extends` for every ancestor; the grammar does not tell an interface from a contract, so there is no `implements`
- [ ] R: R has no interface declaration; `setClassUnion` is not recorded
- — HTML: HTML is markup; it has no implements interface / trait
- — CSS: CSS is markup; it has no implements interface / trait
- — XML: XML is markup; it has no implements interface / trait
- — XAML: XAML is markup; it has no implements interface / trait
- — Markdown: Markdown is markup; it has no implements interface / trait

*Done when:* Interface or trait implementation gives `implements`, owned by the implementing type.


### RE07 Interface extends interface / supertrait

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 11 | 0 | 0 | 0 | 14 |

- [x] Rust: `ChildTrait: ParentTrait` produces an `extends` relation
- — Python: Python has no interface extends interface / supertrait
- [x] JS/TS: `P_Iface` extends `P_Ext`
- [x] Java: `interface B extends A` → `extends`, to an `interface` only
- [x] Kotlin: `interface B : A` → `extends`, to an `interface` only
- [x] C#: `IP_Iface2 : IP_Ext2` → `extends`
- — C++: C++ has no interface extends interface / supertrait
- [x] Go: an embedded interface gives `extends`
- [x] PHP: `ChildContract` extends `Contract` (MCT probe)
- — Lua: Lua has no interface extends interface / supertrait
- — GDScript: No interface inheritance syntax.
- — Bash: Bash has no interface extends interface / supertrait
- — PowerShell: PowerShell has no interface extends interface / supertrait
- — C: C has no interface inheritance
- [x] Objective-C: `@protocol P <Q>` gives `extends Q`
- [x] Swift: `protocol P: Q` gives `extends Q`
- — Ruby: Ruby has no interfaces; a module including a module is RE06
- [x] Dart: a mixin's `on` clause gives `extends`
- [x] Solidity: `interface I is J` gives `extends J`
- — R: R has no interface inheritance
- — HTML: HTML is markup; it has no interface extends interface / supertrait
- — CSS: CSS is markup; it has no interface extends interface / supertrait
- — XML: XML is markup; it has no interface extends interface / supertrait
- — XAML: XAML is markup; it has no interface extends interface / supertrait
- — Markdown: Markdown is markup; it has no interface extends interface / supertrait

*Done when:* Interface inheritance gives `extends`.


### RE08 Decorator / annotation / attribute

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 9 | 1 | 3 | 0 | 12 |

- [x] Rust: `#[derive(Clone)]` produces a `references` relation to `Clone`; compiler attributes such as `#[cfg]` are ignored
- [x] Python: `@abc.abstractmethod` and `@login_required` → `references`
- [x] JS/TS: `@f`, `@x.f` and `@f(…)` give `calls f` from the decorated class, field or method (a parameter's from its method)
- [x] Java: `@Entity` → `references Entity`, to an annotation type only
- [x] Kotlin: `@Marker` → `references Marker`, to a class only
- [x] C#: `references XAttribute`
- — C++: C++ has no decorator / annotation / attribute
- — Go: Go has no decorator / annotation / attribute
- [x] PHP: `#[Attr]` → `references`
- — Lua: Lua has no decorator / annotation / attribute
- [x] GDScript: Annotations are recorded as references.
- — Bash: Bash has no decorator / annotation / attribute
- — PowerShell: PowerShell has no decorator / annotation / attribute
- — C: C has no decorators or attributes
- [ ] Objective-C: `__attribute__` and availability macros are not recorded
- [ ] Swift: attributes such as `@objc` and property wrappers are not recorded
- — Ruby: Ruby has no decorators or attributes; macros such as `has_many` are calls (RE01)
- [x] Dart: an annotation gives `references` to its constant or class, `@override` excepted (`tests/names.rs`)
- [~] Solidity: `override(A)` and `using L for T` give `references`; a bare `override` and `virtual` are not recorded (`tests/uses.rs`)
- [ ] R: R has no decorators; roxygen tags in comments are not read
- — HTML: HTML is markup; it has no decorator / annotation / attribute
- — CSS: CSS is markup; it has no decorator / annotation / attribute
- — XML: XML is markup; it has no decorator / annotation / attribute
- — XAML: XAML is markup; it has no decorator / annotation / attribute
- — Markdown: Markdown is markup; it has no decorator / annotation / attribute

*Done when:* Decorator or attribute gives a `references` relation.


### RE09 Struct / type embedding

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 0 | 0 | 0 | 24 |


- — Rust: Rust has no struct / type embedding
- — Python: Python has no struct / type embedding
- — JS/TS: JS/TS has no struct / type embedding
- — Java: Java has no struct / type embedding
- — Kotlin: Kotlin has no struct / type embedding
- — C#: C# has no struct / type embedding
- — C++: C++ has no struct / type embedding
- [x] Go: embedded `P_Embedded` gives `extends`
- — PHP: PHP has no struct / type embedding
- — Lua: Lua has no struct / type embedding
- — GDScript: No type embedding declaration.
- — Bash: Bash has no struct / type embedding
- — PowerShell: PowerShell has no struct / type embedding
- — C: C has no struct embedding
- — Objective-C: Objective-C has no struct embedding
- — Swift: Swift has no struct embedding
- — Ruby: Ruby has no struct embedding
- — Dart: Dart has no struct embedding
- — Solidity: Solidity has no struct embedding
- — R: R has no struct embedding
- — HTML: HTML is markup; it has no struct / type embedding
- — CSS: CSS is markup; it has no struct / type embedding
- — XML: XML is markup; it has no struct / type embedding
- — XAML: XAML is markup; it has no struct / type embedding
- — Markdown: Markdown is markup; it has no struct / type embedding

*Done when:* Embedded field or type gives a relation.


### RE10 Cross-language HTTP link

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 13 | 7 | 0 | 4 |

- [~] Rust: axum and Actix Web routes are declarations; `reqwest`/`ureq` calls with an absolute URL to this machine are uses
- [~] Python: Flask/Quart/FastAPI/Starlette route decorators; `requests`/`httpx`/`client`/`self.client` calls with a literal path; `urlopen` with an absolute URL to this machine
- [~] JS/TS: `fetch`, `axios.<method>`, `$.ajax`/`$.get`/`$.post`, `xhr.open("GET", "/x")` and Express routes; other frameworks are not read
- [~] Java: Spring `@GetMapping` family and `@RequestMapping` (class prefix); JAX-RS `@GET` with `@Path`; Retrofit `@GET("/x")` (a use; a path without a leading slash is skipped); MockMvc `get("/x")`
- [~] Kotlin: Spring mappings with the class prefix; Retrofit `@GET("/x")` is a use (a path without a leading slash is skipped); Ktor `get("/x") { }` has no named handler
- [~] C#: ASP.NET `[HttpGet]` with `[Route]` prefix, minimal-API `MapGet`, `HttpClient.GetAsync`, Refit `[Get("/x")]` (a path without a leading slash is skipped); `[controller]` tokens skipped
- [~] C++: cpp-httplib `svr.Get("/x", handler)` and `cli.Get("/x")`; Crow `CROW_ROUTE(app, "/x")(handler)` with `.methods(..)`; Drogon not read
- [~] Go: `HandleFunc("GET /x", h)`, gin/echo/fiber/chi `r.GET`, `httptest.NewRequest`, `http.Get`/`Post`/`Head` with an absolute URL to this machine
- [~] PHP: Symfony `#[Route]`, Laravel test `$this->getJson`, Guzzle `$client->get`; Laravel `Route::get` is in another file
- [~] Lua: Lapis `app:get("/x", handler)`, `ngx.location.capture` and lua-resty-http `request_uri("http://localhost/x")`
- [x] GDScript: `HTTPRequest.request` with a literal URL to this machine, or a constant holding one, and a known method is a use linked to the server handler.
- [~] Bash: `curl` and `wget` to this machine (use only)
- [~] PowerShell: `Invoke-RestMethod`/`Invoke-WebRequest` to this machine (use only)
- [ ] C: no HTTP route detection
- [ ] Objective-C: no HTTP route detection
- [ ] Swift: no HTTP route detection
- [ ] Ruby: no HTTP route detection
- [ ] Dart: no HTTP route detection
- [ ] Solidity: no HTTP route detection
- [ ] R: no HTTP route detection
- [~] HTML: `<form action method>` is a use; `<a href>` and `<script>` calls are not read
- — CSS: CSS is markup; it has no cross-language HTTP link
- — XML: XML is markup; it has no cross-language HTTP link
- — XAML: XAML is markup; it has no cross-language HTTP link
- — Markdown: Markdown is markup; it has no cross-language HTTP link

*Done when:* A literal server route and client call link to the route handler.

## Search and lookup

### SE01 Find a definition

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 17 | 0 | 0 | 3 | 5 |

- [x] Rust: `find_symbol("top_level")` returns a `function`
- [x] Python: `find_symbol`
- [x] JS/TS: `list_symbols`
- [x] Java: `list_symbols`
- [x] Kotlin: `list_symbols`
- [x] C#: `list_symbols`
- [x] C++: `list_symbols`
- [x] Go: `list_symbols`
- [x] PHP: `list_symbols`
- [x] Lua: `list_symbols`
- [x] GDScript: Definitions appear through the shared query tools.
- [x] Bash: `list_symbols`
- [x] PowerShell: `list_symbols`
- [?] C: not verified
- [?] Objective-C: not verified
- [?] Swift: not verified
- [x] Ruby: `find_symbol` finds classes and methods across files, with their parent (`tests/index_integration.rs`)
- [x] Dart: `find_symbol` finds classes and methods across files, with their parent (`tests/index_integration.rs`)
- [x] Solidity: `find_symbol` finds contracts and functions across files, with their parent (`tests/index_integration.rs`)
- [x] R: `find_symbol` finds classes and methods across files, with their parent (`tests/index_integration.rs`)
- — HTML: HTML is markup; it has no find a definition
- — CSS: CSS is markup; it has no find a definition
- — XML: XML is markup; it has no find a definition
- — XAML: XAML is markup; it has no find a definition
- — Markdown: Markdown is markup; it has no find a definition

*Done when:* `find_symbol`, `list_symbols` and `search_symbols` return the symbol.


### SE02 Callers and callees

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 17 | 0 | 0 | 3 | 5 |

- [x] Rust: `audit_macro!` and an imported function called inside a macro (`println!("{}", helper(x))`) are `calls`
- [x] Python: `find_calls`, `find_callers`
- [x] JS/TS: `find_callers p_top`
- [x] Java: `find_calls`
- [x] Kotlin: `useIt` calls `mx`
- [x] C#: `find_callers P_M`
- [x] C++: `find_calls p_use`
- [x] Go: `main.go` calls `P_Helper`
- [x] PHP: `find_calls p_am`
- [x] Lua: `find_calls`
- [x] GDScript: `find_callers` and `find_calls` list calls in both directions, including editor signal connections in `.tscn` scenes. An untyped receiver stays ambiguous.
- [x] Bash: `main.sh` calls `p_helper`
- [x] PowerShell: `find_calls p_top`
- [?] C: not verified
- [?] Objective-C: not verified
- [?] Swift: not verified
- [x] Ruby: `find_calls` and `find_callers` across files (`tests/index_integration.rs`, `tests/inheritance.rs`)
- [x] Dart: `find_calls` and `find_callers` across files, `super` calls included (`tests/index_integration.rs`, `tests/inheritance.rs`)
- [x] Solidity: `find_calls` and `find_callers` across files, base constructors included (`tests/index_integration.rs`, `tests/inheritance.rs`)
- [x] R: `find_calls` and `find_callers` across files, `super` and constructor calls included (`tests/index_integration.rs`, `tests/inheritance.rs`)
- — HTML: HTML is markup; it has no callers and callees
- — CSS: CSS is markup; it has no callers and callees
- — XML: XML is markup; it has no callers and callees
- — XAML: XAML is markup; it has no callers and callees
- — Markdown: Markdown is markup; it has no callers and callees

*Done when:* `find_callers` and `find_calls` return the relation, including inside macros.


### SE03 Every use

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 11 | 6 | 0 | 3 | 5 |

- [~] Rust: `find_references`: constants, statics, imported values and trait bounds are `references`; a constant in a format string (`"{MAX}"`) or a `thread_local!` static is not
- [x] Python: references to `abstractmethod`
- [x] JS/TS: references through `import`
- [x] Java: references to `p_helper`
- [x] Kotlin: references to `p_helper`
- [~] C#: static class used only as a qualifier gets no reference
- [~] C++: `P_St s;` gives no reference
- [~] Go: a composite literal references its type; a type named only in a declaration (`var w Widget`) gets no reference
- [x] PHP: references to `p_helper`
- [~] Lua: `find_references`: a nested table class (`W.Widget`) used only as a qualifier (`W.Widget.make()`) gets no reference; the call to `make` resolves
- [x] GDScript: Identifier, member, signal and annotation uses are references. Scenes, resources, autoloads and preloads reference the scripts they use.
- [x] Bash: references to `p_helper`
- [x] PowerShell: references to `p_helper`
- [?] C: not verified
- [?] Objective-C: not verified
- [?] Swift: not verified
- [x] Ruby: `find_references` lists every constant use, `extends`, `implements`, `imports`, aliases and symbols that name a method of the type (`tests/inheritance.rs`, `tests/scope_and_objects.rs`)
- [x] Dart: `find_references` lists `extends`, `implements`, `imports`, calls, written types, tear-offs, and constants or members read as `name`, `T.name` or `this.name`; `x.name` of an unknown type is not listed (`tests/names.rs`, `tests/inheritance.rs`, `tests/index_integration.rs`)
- [~] Solidity: `find_references` lists `extends`, `imports` and uses of types, state variables, constants, enum values and functions as values (`tests/inheritance.rs`, `tests/uses.rs`); a struct field read through a variable is not recorded
- [x] R: `find_references` lists `extends` and `imports` across files (`tests/inheritance.rs`, `tests/index_integration.rs`)
- — HTML: HTML is markup; it has no every use
- — CSS: CSS is markup; it has no every use
- — XML: XML is markup; it has no every use
- — XAML: XAML is markup; it has no every use
- — Markdown: Markdown is markup; it has no every use

*Done when:* `find_references` returns each use of the symbol.


### SE04 Blast radius and context

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 12 | 5 | 0 | 3 | 5 |

- [~] Rust: `impact_analysis`, `build_context_pack`: same gap as callers (macros)
- [x] Python: `build_context_pack` lists the base class
- [x] JS/TS: `build_context_pack`, `impact_analysis` and `find_tests`, with the tests that `test()` and `it()` declare
- [x] Java: `build_context_pack`
- [x] Kotlin: `build_context_pack(outer)` returns the nested callee
- [~] C#: `impact_analysis`, `build_context_pack`: same gaps as references
- [~] C++: `impact_analysis`, `build_context_pack`: same gaps as references
- [~] Go: `impact_analysis`, `build_context_pack`: same gaps as references
- [x] PHP: `build_context_pack`
- [~] Lua: `impact_analysis`, `build_context_pack`: same gaps as references
- [x] GDScript: `impact_analysis` and `build_context_pack` include callers, references and GUT tests (`test_*.gd`, `tests/`).
- [x] Bash: `build_context_pack(P_Helper)` returned its caller
- [x] PowerShell: `build_context_pack(P_Helper)` returns its caller
- [?] C: not verified
- [?] Objective-C: not verified
- [?] Swift: not verified
- [x] Ruby: `impact_analysis(audit)` reaches its caller `post` (`omni_tools.rs`)
- [x] Dart: `impact_analysis(Cart)` reaches its caller `emptyCart` (`omni_tools.rs`)
- [x] Solidity: `impact_analysis(_pay)` reaches its caller `release` (`omni_tools.rs`)
- [x] R: `impact_analysis(fit_trend)` reaches its caller `report_trend` (`omni_tools.rs`)
- — HTML: HTML is markup; it has no blast radius and context
- — CSS: CSS is markup; it has no blast radius and context
- — XML: XML is markup; it has no blast radius and context
- — XAML: XAML is markup; it has no blast radius and context
- — Markdown: Markdown is markup; it has no blast radius and context

*Done when:* `impact_analysis` and `build_context_pack` include callers, references and tests.


### SE05 Exact text in strings

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 6 | 0 | 14 | 0 | 5 |

- [x] Rust: exact phrase query finds the `SEARCH_TEXT` literal
- [ ] Python: exact phrase query does not list the `page.html` literal
- [ ] JS/TS: exact-phrase query finds no literal string in the indexed TSX fixture
- [ ] Java: literal not collected
- [ ] Kotlin: literal not collected
- [ ] C#: literal not collected
- [ ] C++: literal not collected
- [ ] Go: literal not collected
- [ ] PHP: literal not collected
- [ ] Lua: literal not collected
- [x] GDScript: Prose string literals are available for exact text search.
- [ ] Bash: literal not collected
- [ ] PowerShell: literal not collected
- [ ] C: string literals are not collected
- [ ] Objective-C: string literals are not collected
- [ ] Swift: string literals are not collected
- [x] Ruby: `"…"`, `'…'` and heredoc text is collected, cut at each `#{…}`
- [x] Dart: single, double and triple-quoted string text is collected, cut at each `$x` or `${…}`; raw strings are skipped (`tests/literals.rs`)
- [x] Solidity: `"…"`, `'…'` and `unicode"…"` text is collected; import paths are skipped (`tests/literals.rs`)
- [x] R: `"…"`, `'…'` and raw `r"(…)"` text is collected; names given to `library` or `source` are skipped (`tests/literals.rs`)
- — HTML: HTML is markup; it has no exact text in strings
- — CSS: CSS is markup; it has no exact text in strings
- — XML: XML is markup; it has no exact text in strings
- — XAML: XAML is markup; it has no exact text in strings
- — Markdown: Markdown is markup; it has no exact text in strings

*Done when:* `hybrid_search` with a `"quoted"` query finds literal text.


## Code quality

### QU01 Dead code

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 12 | 5 | 0 | 3 | 5 |

- [x] Rust: unused functions and types are reported; `Inner`, macros and associated types of trait impls are not false positives
- [x] Python: unused function and class reported
- [x] JS/TS: unused function and class reported
- [~] Java: only types: `P_UnusedK` reported, `p_unused` method skipped
- [x] Kotlin: top-level function and class reported
- [~] C#: methods skipped; unused class reported
- [~] C++: unused function and class reported; declaration-only case not exercised
- [~] Go: unused struct and function reported; a struct used only as a declared type is reported
- [x] PHP: function and class reported
- [~] Lua: free functions are candidates; table methods not exercised
- [x] GDScript: A class used only by a scene, a resource, an autoload or a preload is not reported. Engine callbacks such as `_ready` are methods, which dead code does not check.
- [x] Bash: unused function reported
- [x] PowerShell: unused function reported
- [?] C: not verified
- [?] Objective-C: not verified
- [?] Swift: not verified
- [x] Ruby: unused functions and classes are reported, ones only used by a bare call, a constant or `method(:x)` are not; methods are never candidates (`tests/unused/`)
- [x] Dart: unused top-level functions and classes are reported, used ones are not (`tests/unused.rs`)
- [x] Solidity: unused free functions and contracts are reported, used ones are not; a deployed contract with no caller in the repository is reported too (`tests/unused.rs`)
- [x] R: unused functions and classes are reported, used ones are not (`tests/unused.rs`)
- — HTML: HTML is markup; it has no dead code
- — CSS: CSS is markup; it has no dead code
- — XML: XML is markup; it has no dead code
- — XAML: XAML is markup; it has no dead code
- — Markdown: Markdown is markup; it has no dead code

*Done when:* `find_dead_code` reports unused symbols of the kinds it checks, without false positives.


### QU02 Repeated code

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 9 | 0 | 11 | 0 | 5 |

- [x] Rust: `duplicate_one` and `duplicate_two` form a candidate group at 2 lines / 5 tokens
- [x] Python: `duplicate_one` and `duplicate_two` form a candidate group at 2 lines / 5 tokens
- [x] JS/TS: every function and method, assigned functions and tests included (`tests/duplicates.rs`)
- [ ] Java: listed under `unsupported_languages`
- [ ] Kotlin: listed under `unsupported_languages`
- [ ] C#: listed under `unsupported_languages`
- [ ] C++: listed under `unsupported_languages`
- [ ] Go: listed under `unsupported_languages`
- [ ] PHP: listed under `unsupported_languages`
- [x] Lua: listed as supported by `duplicates` (group not exercised)
- [x] GDScript: The shared token registry includes GDScript.
- [ ] Bash: listed under `unsupported_languages`
- [ ] PowerShell: listed under `unsupported_languages`
- [ ] C: no token source for `duplicates`
- [ ] Objective-C: no token source for `duplicates`
- [ ] Swift: no token source for `duplicates`
- [x] Ruby: `RubyTokenSource`: the same method body in two files is one group, different bodies none (`tests/duplicates.rs`)
- [x] Dart: `DartTokenSource`: the same method body in two files is one group, different bodies none (`tests/duplicates.rs`)
- [x] Solidity: `SolidityTokenSource`: the same function body in two files is one group, different bodies none (`tests/duplicates.rs`)
- [x] R: `RTokenSource`: the same function body in two files is one group, different bodies none (`tests/duplicates.rs`)
- — HTML: HTML is markup; it has no repeated code
- — CSS: CSS is markup; it has no repeated code
- — XML: XML is markup; it has no repeated code
- — XAML: XAML is markup; it has no repeated code
- — Markdown: Markdown is markup; it has no repeated code

*Done when:* `mct-cli duplicates` covers the language (it has a token source).


## Structure

### ST01 Import graph

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 11 | 6 | 0 | 3 | 5 |

- [x] Rust: `src/lib.rs → src/dependency.rs`; external `Add` is listed separately
- [x] Python: `src/audit.py → src/sibling.py`; standard and framework imports are listed as external
- [x] JS/TS: local import edge verified in the earlier probe; framework files outside `.ts`/`.tsx` are not indexed
- [x] Java: `get_dependency_graph`
- [~] Kotlin: alias import adds a false external entry
- [x] C#: `get_dependency_graph`
- [~] C++: `#include "lib.h"` also listed as external
- [~] Go: `get_dependency_graph`: edges correct; the module import path is also listed as external
- [~] PHP: resolved `require_once` path also listed as external
- [x] Lua: edge `main → lib`, no external
- [x] GDScript: Literal script, scene and resource paths resolve within the Godot project (`res://` or relative), with no false externals. A computed load is outside the graph.
- [~] Bash: resolved `source` path also listed as external
- [~] PowerShell: dot-sourced path also listed as external
- [?] C: not verified
- [?] Objective-C: not verified
- [?] Swift: not verified
- [x] Ruby: `require_relative` resolves to the file next to the requiring one; `require 'a/b'` only to a `b.rb` under `a`; a gem stays unresolved
- [x] Dart: relative imports resolve to the imported file across directories (`tests/depgraph.rs`)
- [x] Solidity: relative imports resolve to the imported file across directories; a package path keeps its directory (`tests/depgraph.rs`)
- [x] R: `source("R/f.R")` resolves to that file from the project root; `library(x)` is an external package (`tests/depgraph.rs`)
- — HTML: HTML is markup; it has no import graph
- — CSS: CSS is markup; it has no import graph
- — XML: XML is markup; it has no import graph
- — XAML: XAML is markup; it has no import graph
- — Markdown: Markdown is markup; it has no import graph

*Done when:* `get_dependency_graph` shows local import edges without false external entries.


### ST02 File outline

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 12 | 5 | 0 | 3 | 5 |

- [x] Rust: declarations shown with bodies collapsed; nested function retained
- [~] Python: `get_file_skeleton`: declaration-line fallback, as for Lua/Bash/PowerShell; a one-line body remains visible
- [x] JS/TS: `get_file_skeleton(src/audit.tsx)` returned declarations with collapsed bodies
- [x] Java: `get_file_skeleton` returned top-level interface/class declarations
- [x] Kotlin: `get_file_skeleton` returned declarations and nested function
- [x] C#: `get_file_skeleton(src/Audit.cs)` returned the top-level outline
- [x] C++: `get_file_skeleton` returned class, alias and function declarations
- [x] Go: braces collapsed
- [x] PHP: `get_file_skeleton` returned class and function declarations
- [~] Lua: declaration line and placeholder; one-line function shown whole
- [x] GDScript: The script class members and nested class headers appear with bodies collapsed.
- [~] Bash: `get_file_skeleton`: declaration line only; a one-line function is shown whole, then a placeholder
- [~] PowerShell: declaration line and placeholder
- [?] C: not verified
- [?] Objective-C: not verified
- [?] Swift: not verified
- [~] Ruby: `get_file_skeleton`: declaration-line fallback, as for Python and Lua (bodies end with `end`, not braces)
- [x] Dart: Dart bodies are braces, so the skeleton collapses them (`omni_tools.rs`)
- [x] Solidity: Solidity bodies are braces, so the skeleton collapses them (`omni_tools.rs`)
- [x] R: R function bodies are braces, so the skeleton collapses them (`omni_tools.rs`)
- — HTML: HTML is markup; it has no file outline
- — CSS: CSS is markup; it has no file outline
- — XML: XML is markup; it has no file outline
- — XAML: XAML is markup; it has no file outline
- — Markdown: Markdown is markup; it has no file outline

*Done when:* `get_file_skeleton` shows the file's declarations with bodies collapsed.


### ST03 Declared dependencies

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 0 | 11 | 0 | 6 |

- [x] Rust: `get_indexing_status` reports `serde 1.0.0` from `Cargo.toml`
- [x] Python: `requirements.txt`, `pyproject.toml` (PEP 621 dependencies and extras, PEP 735 groups, Poetry) and `Pipfile` counted; `setup.py`/`setup.cfg` are not read
- [x] JS/TS: `package.json` counted
- [ ] Java: `pom.xml` not counted
- [ ] Kotlin: `build.gradle.kts` is not reported as a dependency manifest
- [x] C#: `.csproj` `PackageReference` counted (attribute or `<Version>` element); `Directory.Packages.props` and `packages.config` are not read
- [ ] C++: `CMakeLists.txt` is not reported as a dependency manifest
- [x] Go: `go.mod` counted
- [x] PHP: `composer.json` `require` and `require-dev` counted
- [x] Lua: `.rockspec` `dependencies` counted; the `lua` interpreter entry is skipped
- [x] GDScript: `get_indexing_status` lists the editor plugins `project.godot` enables. Godot declares no package versions.
- — Bash: Bash scripts have no package manifest
- [ ] PowerShell: `.psd1` module manifest is not reported by status
- [ ] C: C has no manifest the index reads
- [ ] Objective-C: no manifest the index reads (CocoaPods, Swift Package Manager)
- [ ] Swift: no manifest the index reads (`Package.swift`, CocoaPods)
- [ ] Ruby: no manifest the index reads (`Gemfile`, `*.gemspec`)
- [ ] Dart: `pubspec.yaml` is not read
- [ ] Solidity: no manifest the index reads (`foundry.toml`, `hardhat.config`)
- [ ] R: `DESCRIPTION` and `renv.lock` are not read
- — HTML: HTML is markup; it has no declared dependencies
- — CSS: CSS is markup; it has no declared dependencies
- — XML: XML is markup; it has no declared dependencies
- — XAML: XAML is markup; it has no declared dependencies
- — Markdown: Markdown is markup; it has no declared dependencies

*Done when:* `get_indexing_status` reads the language's manifest.


## Markup and style features

Each markup feature lists all 25 languages. Code languages have no markup features: they are marked not applicable.

### MK01 Find a definition

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 5 | 0 | 0 | 0 | 20 |


- — Rust: code language; markup feature does not apply
- — Python: code language; markup feature does not apply
- — JS/TS: code language; markup feature does not apply
- — Java: code language; markup feature does not apply
- — Kotlin: code language; markup feature does not apply
- — C#: code language; markup feature does not apply
- — C++: code language; markup feature does not apply
- — Go: code language; markup feature does not apply
- — PHP: code language; markup feature does not apply
- — Lua: code language; markup feature does not apply
- — GDScript: GDScript is a code language.
- — Bash: code language; markup feature does not apply
- — PowerShell: code language; markup feature does not apply
- — C: code language; markup feature does not apply
- — Objective-C: code language; markup feature does not apply
- — Swift: code language; markup feature does not apply
- — Ruby: code language; markup feature does not apply
- — Dart: code language; markup feature does not apply
- — Solidity: code language; markup feature does not apply
- — R: code language; markup feature does not apply
- [x] HTML: by `id`
- [x] CSS: by selector
- [x] XML: by `id`, `name` or `Name`
- [x] XAML: by `x:Name`
- [x] Markdown: notes and headings

*Done when:* Element, selector, heading or note is found by its name.


### MK02 Find references

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 4 | 0 | 1 | 0 | 20 |


- — Rust: code language; markup feature does not apply
- — Python: code language; markup feature does not apply
- — JS/TS: code language; markup feature does not apply
- — Java: code language; markup feature does not apply
- — Kotlin: code language; markup feature does not apply
- — C#: code language; markup feature does not apply
- — C++: code language; markup feature does not apply
- — Go: code language; markup feature does not apply
- — PHP: code language; markup feature does not apply
- — Lua: code language; markup feature does not apply
- — GDScript: GDScript is a code language.
- — Bash: code language; markup feature does not apply
- — PowerShell: code language; markup feature does not apply
- — C: code language; markup feature does not apply
- — Objective-C: code language; markup feature does not apply
- — Swift: code language; markup feature does not apply
- — Ruby: code language; markup feature does not apply
- — Dart: code language; markup feature does not apply
- — Solidity: code language; markup feature does not apply
- — R: code language; markup feature does not apply
- [x] HTML: `#id`, and `.class` of any element
- [x] CSS: HTML class and ID selectors resolve to their CSS elements (integration tests)
- [ ] XML: XML parser emits no references or other relations (corpus and parse tests)
- [x] XAML: event handler names
- [x] Markdown: wiki links and anchors

*Done when:* `find_references` returns the links to the element.


### MK03 Dead code

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | 5 | 0 | 20 |


- — Rust: code language; markup feature does not apply
- — Python: code language; markup feature does not apply
- — JS/TS: code language; markup feature does not apply
- — Java: code language; markup feature does not apply
- — Kotlin: code language; markup feature does not apply
- — C#: code language; markup feature does not apply
- — C++: code language; markup feature does not apply
- — Go: code language; markup feature does not apply
- — PHP: code language; markup feature does not apply
- — Lua: code language; markup feature does not apply
- — GDScript: GDScript is a code language.
- — Bash: code language; markup feature does not apply
- — PowerShell: code language; markup feature does not apply
- — C: code language; markup feature does not apply
- — Objective-C: code language; markup feature does not apply
- — Swift: code language; markup feature does not apply
- — Ruby: code language; markup feature does not apply
- — Dart: code language; markup feature does not apply
- — Solidity: code language; markup feature does not apply
- — R: code language; markup feature does not apply
- [ ] HTML: `find_dead_code` reports no candidates for a markup-only project
- [ ] CSS: `find_dead_code` reports no candidates for a markup-only project
- [ ] XML: `find_dead_code` reports no candidates for a markup-only project
- [ ] XAML: `find_dead_code` reports no candidates for a markup-only project
- [ ] Markdown: `find_dead_code` reports no candidates for a markup-only project

*Done when:* `find_dead_code` reports unused elements. Markup is never reported.


### MK04 Repeated code

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | 5 | 0 | 20 |


- — Rust: code language; markup feature does not apply
- — Python: code language; markup feature does not apply
- — JS/TS: code language; markup feature does not apply
- — Java: code language; markup feature does not apply
- — Kotlin: code language; markup feature does not apply
- — C#: code language; markup feature does not apply
- — C++: code language; markup feature does not apply
- — Go: code language; markup feature does not apply
- — PHP: code language; markup feature does not apply
- — Lua: code language; markup feature does not apply
- — GDScript: GDScript is a code language.
- — Bash: code language; markup feature does not apply
- — PowerShell: code language; markup feature does not apply
- — C: code language; markup feature does not apply
- — Objective-C: code language; markup feature does not apply
- — Swift: code language; markup feature does not apply
- — Ruby: code language; markup feature does not apply
- — Dart: code language; markup feature does not apply
- — Solidity: code language; markup feature does not apply
- — R: code language; markup feature does not apply
- [ ] HTML: markup-only `duplicates` run produced zero candidates
- [ ] CSS: markup-only `duplicates` run produced zero candidates
- [ ] XML: markup-only `duplicates` run produced zero candidates
- [ ] XAML: markup-only `duplicates` run produced zero candidates
- [ ] Markdown: markup-only `duplicates` run produced zero candidates

*Done when:* `mct-cli duplicates` covers the language.


### MK05 Import graph

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 4 | 1 | 0 | 20 |


- — Rust: code language; markup feature does not apply
- — Python: code language; markup feature does not apply
- — JS/TS: code language; markup feature does not apply
- — Java: code language; markup feature does not apply
- — Kotlin: code language; markup feature does not apply
- — C#: code language; markup feature does not apply
- — C++: code language; markup feature does not apply
- — Go: code language; markup feature does not apply
- — PHP: code language; markup feature does not apply
- — Lua: code language; markup feature does not apply
- — GDScript: GDScript is a code language.
- — Bash: code language; markup feature does not apply
- — PowerShell: code language; markup feature does not apply
- — C: code language; markup feature does not apply
- — Objective-C: code language; markup feature does not apply
- — Swift: code language; markup feature does not apply
- — Ruby: code language; markup feature does not apply
- — Dart: code language; markup feature does not apply
- — Solidity: code language; markup feature does not apply
- — R: code language; markup feature does not apply
- [~] HTML: `<link>` edge to CSS; script source not resolved
- [~] CSS: local `@import` edge, also listed as external
- [ ] XML: parser emits no imports (confirmed by parse tests)
- [~] XAML: relative source resolves; absolute `pack:` source emits no import relation
- [~] Markdown: only `![[embeds]]` are edges

*Done when:* `get_dependency_graph` shows local file edges.


### MK06 File outline

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 5 | 0 | 0 | 0 | 20 |


- — Rust: code language; markup feature does not apply
- — Python: code language; markup feature does not apply
- — JS/TS: code language; markup feature does not apply
- — Java: code language; markup feature does not apply
- — Kotlin: code language; markup feature does not apply
- — C#: code language; markup feature does not apply
- — C++: code language; markup feature does not apply
- — Go: code language; markup feature does not apply
- — PHP: code language; markup feature does not apply
- — Lua: code language; markup feature does not apply
- — GDScript: GDScript is a code language.
- — Bash: code language; markup feature does not apply
- — PowerShell: code language; markup feature does not apply
- — C: code language; markup feature does not apply
- — Objective-C: code language; markup feature does not apply
- — Swift: code language; markup feature does not apply
- — Ruby: code language; markup feature does not apply
- — Dart: code language; markup feature does not apply
- — Solidity: code language; markup feature does not apply
- — R: code language; markup feature does not apply
- [x] HTML: `get_file_skeleton` returns its element outline
- [x] CSS: `get_file_skeleton` returns its selector outline
- [x] XML: `get_file_skeleton` returns its element outline
- [x] XAML: `get_file_skeleton` returns its element outline
- [x] Markdown: `get_file_skeleton` returns its heading outline

*Done when:* `get_file_skeleton` shows the structure of the file.


### MK07 Exact text in strings

| Done | Partial | Not done | Not verified | Not applicable |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | 5 | 0 | 20 |


- — Rust: code language; markup feature does not apply
- — Python: code language; markup feature does not apply
- — JS/TS: code language; markup feature does not apply
- — Java: code language; markup feature does not apply
- — Kotlin: code language; markup feature does not apply
- — C#: code language; markup feature does not apply
- — C++: code language; markup feature does not apply
- — Go: code language; markup feature does not apply
- — PHP: code language; markup feature does not apply
- — Lua: code language; markup feature does not apply
- — GDScript: GDScript is a code language.
- — Bash: code language; markup feature does not apply
- — PowerShell: code language; markup feature does not apply
- — C: code language; markup feature does not apply
- — Objective-C: code language; markup feature does not apply
- — Swift: code language; markup feature does not apply
- — Ruby: code language; markup feature does not apply
- — Dart: code language; markup feature does not apply
- — Solidity: code language; markup feature does not apply
- — R: code language; markup feature does not apply
- [ ] HTML: exact-phrase query does not find HTML text content
- [ ] CSS: exact-phrase query does not find CSS source text
- [ ] XML: exact-phrase query does not find XML text content
- [ ] XAML: exact-phrase query does not find XAML source text
- [ ] Markdown: exact-phrase query does not find Markdown paragraph text

*Done when:* `hybrid_search` with a `"quoted"` query finds literal text.


