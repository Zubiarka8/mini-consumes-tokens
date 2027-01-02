# Parser checklists by language

> **Verification status:** checked on 2026-11-04 with `mct-cli` (debug build, commit `bb5eb03`) against
> probe fixtures. `[?]` means the feature was not exercised in that check; it does not mean the feature is
> missing. The Rust section was re-probed on 2026-11-09 against the current parser. The earlier record is the 2026-10-19 probe at commit `71ec6d0`.

> The marks and notes of the twelve source languages follow the scored lists in
> [symbol-coverage.md](../symbol-coverage.md) (synced 2026-11-15); that page is the one kept up to date. Rows
> of the markup languages are unchanged.

Secondary view. One checklist per language, all 25 languages. Definitions are in [features.md](../features.md).
Same data as [by-feature.md](by-feature.md).

Marks:

- `[x]` done
- `[~]` partial: works only in some forms; the note says which
- `[ ]` not done
- `[?]` not verified

Every feature the language does not have is named under *Not applicable*, with the reason. Those are left out of its counts.

## Summary

| Language | Done | Partial | Not done | Not verified | Not applicable |
|---|--:|--:|--:|--:|--:|
| Rust | 33 | 4 | 1 | 0 | 17 |
| Python | 30 | 7 | 3 | 0 | 15 |
| JS/TS | 34 | 9 | 3 | 0 | 9 |
| Java | 28 | 5 | 7 | 0 | 15 |
| Kotlin | 31 | 9 | 8 | 0 | 7 |
| C# | 29 | 11 | 8 | 0 | 7 |
| C++ | 26 | 8 | 7 | 0 | 14 |
| Go | 25 | 4 | 3 | 0 | 23 |
| PHP | 30 | 5 | 8 | 0 | 12 |
| Lua | 16 | 7 | 4 | 0 | 28 |
| GDScript | 33 | 0 | 1 | 0 | 21 |
| Bash | 11 | 4 | 3 | 0 | 37 |
| PowerShell | 11 | 4 | 15 | 0 | 25 |
| C | 14 | 1 | 4 | 7 | 29 |
| Objective-C | 24 | 1 | 8 | 7 | 15 |
| Swift | 23 | 5 | 8 | 10 | 9 |
| Ruby | 32 | 2 | 4 | 0 | 17 |
| Dart | 37 | 2 | 4 | 0 | 12 |
| Solidity | 34 | 3 | 2 | 0 | 16 |
| R | 25 | 3 | 6 | 0 | 21 |
| HTML | 4 | 1 | 2 | 0 | 0 |
| CSS | 4 | 1 | 2 | 0 | 0 |
| XML | 3 | 0 | 4 | 0 | 0 |
| XAML | 4 | 1 | 2 | 0 | 0 |
| Markdown | 3 | 1 | 3 | 0 | 0 |

Markup languages use the MK features and their own constructs, at the end.

## Rust (`rust`)

Done 33 · Partial 4 · Not done 1 · Not verified 0 · Not applicable 17

**Functions and methods**

- [x] FN01 Top-level function: `function`
- [x] FN02 Nested function: nested function is indexed with the enclosing function as `parent`
- [x] FN03 Lambda or closure assigned to a name: `let name = |..| ..` closure is a `function` owned by the enclosing function; closures not bound by a plain `let` are not indexed
- [x] FN04 Method: parent is the impl type
- [x] FN06 Destructor / finalizer: `drop` is a `method` owned by `Widget`
- [x] FN07 Operator overload: `add` is a `method` owned by `Widget`
- [x] FN08 Abstract / pure virtual method: required trait method is indexed as `method` in `ChildTrait`
- [ ] FN11 Function assigned to a member: `s.f = Box::new(|| …)` gives no symbol for the function; its calls belong to the function or file around it
**Types and object-oriented programming**

- [x] TY03 Struct: `struct`
- [x] TY04 Union: `union RawValue` is indexed as a `struct` with its fields
- [x] TY06 Interface members: trait method as `method`
- [x] TY07 Trait / mixin: `trait`
- [x] TY08 Enum: `enum`
- [x] TY09 Enum members: variants `Red` and `Green` are `constant` symbols owned by `Color`
- [x] TY15 Type alias: `type` alias
- [x] TY16 Module / namespace / package: file module plus `mod` blocks
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: `Widget.inner` and `Widget.value` are `field` symbols; tuple fields are named `0`, `1`
- [x] DA03 Constant (module or global): `const` → `constant`
- [x] DA04 Global / module-level variable: `static` and `static mut` are `variable`; `const` stays `constant`
- [x] DA05 Local variable: `local_value` is a `variable` owned by its function, like the bindings of `for`, `if let`, `while let` and `match` arms
- [x] DA06 Parameter: `input` is a `variable` owned by its function
- [x] DA07 Macro / preprocessor define: `macro_rules! audit_macro` is a `function`; there is no macro kind
**Relations**

- [x] RE01 Calls: `find_calls(top_level)` returns the call to `nested`
- [x] RE04 Imports: `find_references("Add")` returns its `use` import
- [~] RE06 Implements interface / trait: `impl Trait for T` → `implements`, but owned by the file module, not by `T`
- [x] RE07 Interface extends interface / supertrait: `ChildTrait: ParentTrait` produces an `extends` relation
- [x] RE08 Decorator / annotation / attribute: `#[derive(Clone)]` produces a `references` relation to `Clone`; compiler attributes such as `#[cfg]` are ignored
- [~] RE10 Cross-language HTTP link: axum and Actix Web routes are declarations; `reqwest`/`ureq` calls with an absolute URL to this machine are uses
**Search and lookup**

- [x] SE01 Find a definition: `find_symbol("top_level")` returns a `function`
- [x] SE02 Callers and callees: `audit_macro!` and an imported function called inside a macro (`println!("{}", helper(x))`) are `calls`
- [~] SE03 Every use: `find_references`: constants, statics, imported values and trait bounds are `references`; a constant in a format string (`"{MAX}"`) or a `thread_local!` static is not
- [~] SE04 Blast radius and context: `impact_analysis`, `build_context_pack`: same gap as callers (macros)
- [x] SE05 Exact text in strings: exact phrase query finds the `SEARCH_TEXT` literal
**Code quality**

- [x] QU01 Dead code: unused functions and types are reported; `Inner`, macros and associated types of trait impls are not false positives
- [x] QU02 Repeated code: one REAL group
**Structure**

- [x] ST01 Import graph: `src/lib.rs → src/dependency.rs`; external `Add` is listed separately
- [x] ST02 File outline: `get_file_skeleton` returns declarations with bodies collapsed
- [x] ST03 Declared dependencies: `get_indexing_status` reports `serde 1.0.0` from `Cargo.toml`

**Not applicable:**

- — FN05 Constructor: no constructor keyword; `fn new` is a method
- — FN09 Property accessors (get/set): Rust has no property accessors (get/set)
- — FN10 Overloads kept apart: Rust has no overloads kept apart
- — FN12 Test declared by a call: tests are `#[test]` functions
- — TY01 Class: Rust has no class
- — TY02 Abstract class: Rust has no abstract class
- — TY05 Interface / protocol: traits are TY07
- — TY10 Record / data class: Rust has no record / data class
- — TY11 Nested / inner class: Rust has no nested / inner class
- — TY12 Anonymous class: Rust has no anonymous class
- — TY13 Partial class: Rust has no partial class
- — TY14 Singleton / companion object: Rust has no singleton / companion object
- — DA02 Constructor-promoted field: Rust has no constructor-promoted field
- — RE02 Constructor call: `Foo::new()` is a plain call (RE01)
- — RE03 Super / base constructor call: Rust has no super / base constructor call
- — RE05 Class extends class: Rust has no class extends class
- — RE09 Struct / type embedding: Rust has no struct / type embedding

Markup features (MK) do not apply to code languages.

## Python (`python`)

Done 30 · Partial 7 · Not done 3 · Not verified 0 · Not applicable 15

**Functions and methods**

- [x] FN01 Top-level function: `async def` too
- [~] FN02 Nested function: file skeleton indents `nested`, but parser test confirms `parent` is `None`
- [ ] FN03 Lambda or closure assigned to a name: `find_symbol("assigned_lambda")` returns no symbol
- [x] FN04 Method: parent is the class
- [x] FN05 Constructor: `__init__`
- [x] FN06 Destructor / finalizer: `__del__`
- [x] FN07 Operator overload: `__add__`
- [x] FN08 Abstract / pure virtual method: `@abstractmethod`
- [~] FN09 Property accessors (get/set): getter and setter are two `p_val` rows
- [ ] FN11 Function assigned to a member: `C.f = lambda: …` has no symbol and `self.f = lambda: …` is a `field`; the calls belong to the function or file around it
**Types and object-oriented programming**

- [x] TY01 Class: `class`
- [x] TY02 Abstract class: abstract flag not stored
- [~] TY08 Enum: `Enum` subclass is a `class`
- [~] TY09 Enum members: assignments in an `Enum` subclass are `field` rows of the class, not `constant`
- [x] TY10 Record / data class: `@dataclass` is a `class`; its annotated fields are `field`
- [x] TY11 Nested / inner class: parent is the outer class
- [x] TY15 Type alias: PEP 695 `type X = …`
- [x] TY16 Module / namespace / package: file `module`
**Fields, constants and variables**

- [~] DA01 Field / instance attribute: class-body assignments, annotations and `self.x = …` in a method are `field`; `__slots__` has no symbol
- [x] DA03 Constant (module or global): `X: Final = 1` is `constant`; an unannotated `UPPER = 1` is `variable`, since Python has no constant syntax
- [x] DA04 Global / module-level variable: module assignments are `variable`
- [x] DA05 Local variable: `variable` of its function or method: assignment, `for`, `with … as`, `except … as`, walrus, starred and `match` capture targets; a comprehension's own variable is none
- [x] DA06 Parameter: `variable` of its function or method, a property setter's too; not `self`/`cls`, nor one of a lambda
**Relations**

- [x] RE01 Calls: `caller` → `p_top`
- [x] RE02 Constructor call: `Child(1)` gives `calls Child`
- [x] RE03 Super / base constructor call: `super().__init__()` → `calls super`, `calls __init__`
- [x] RE04 Imports: `from sibling import imported` → `imports`
- [x] RE05 Class extends class: `Child` extends `Base`
- [x] RE08 Decorator / annotation / attribute: `@abc.abstractmethod` and `@login_required` → `references`
- [~] RE10 Cross-language HTTP link: Flask/Quart/FastAPI/Starlette route decorators; `requests`/`httpx`/`client`/`self.client` calls with a literal path; `urlopen` with an absolute URL to this machine
**Search and lookup**

- [x] SE01 Find a definition: `find_symbol`
- [x] SE02 Callers and callees: `find_calls`, `find_callers`
- [x] SE03 Every use: references to `abstractmethod`
- [x] SE04 Blast radius and context: `build_context_pack` lists the base class
- [ ] SE05 Exact text in strings: exact phrase query does not list the `page.html` literal
**Code quality**

- [x] QU01 Dead code: unused function and class reported
- [x] QU02 Repeated code: `duplicate_one` and `duplicate_two` form a candidate group at 2 lines / 5 tokens
**Structure**

- [x] ST01 Import graph: `src/audit.py → src/sibling.py`; standard and framework imports are listed as external
- [~] ST02 File outline: `get_file_skeleton`: declaration-line fallback, as for Lua/Bash/PowerShell; a one-line body remains visible
- [x] ST03 Declared dependencies: `requirements.txt`, `pyproject.toml` (PEP 621 dependencies and extras, PEP 735 groups, Poetry) and `Pipfile` counted; `setup.py`/`setup.cfg` are not read

**Not applicable:**

- — FN10 Overloads kept apart: Python has no overloads kept apart
- — FN12 Test declared by a call: tests are functions and methods
- — TY03 Struct: Python has no struct
- — TY04 Union: Python has no union
- — TY05 Interface / protocol: `typing.Protocol` is a class (TY01)
- — TY06 Interface members: Python has no interface members
- — TY07 Trait / mixin: Python has no trait / mixin
- — TY12 Anonymous class: Python has no anonymous class
- — TY13 Partial class: Python has no partial class
- — TY14 Singleton / companion object: Python has no singleton / companion object
- — DA02 Constructor-promoted field: Python has no constructor-promoted field
- — DA07 Macro / preprocessor define: Python has no macro / preprocessor define
- — RE06 Implements interface / trait: no `implements`; abstract bases use `extends`
- — RE07 Interface extends interface / supertrait: Python has no interface extends interface / supertrait
- — RE09 Struct / type embedding: Python has no struct / type embedding

Markup features (MK) do not apply to code languages.

## JS/TS (`javascript_typescript`)

Done 34 · Partial 9 · Not done 3 · Not verified 0 · Not applicable 9

**Functions and methods**

- [x] FN01 Top-level function: `function`
- [~] FN02 Nested function: nested function is indexed, but parser test confirms `parent` is `None`
- [x] FN03 Lambda or closure assigned to a name: `const p_arrow = …` → `function`
- [x] FN04 Method: `p_m` as `method`
- [x] FN05 Constructor: `constructor` as `method`
- [x] FN08 Abstract / pure virtual method: `abstract m(): T;` → `method` of the class, with its signature
- [~] FN09 Property accessors (get/set): `get` and `set` are two rows
- [~] FN10 Overloads kept apart: overload signatures dropped; implementation kept
- [~] FN11 Function assigned to a member: `X.prototype.f = function`, `this.f = …`, and outside functions `obj.f = …` and `{ f: function }` are `method`s; inside a function the last two stay part of it
- [~] FN12 Test declared by a call: `test("adds", () => {})` and `it(…)`, with their modifiers, are a `function` `test adds`; not a callback passed by name or built by a wrapper, nor `Deno.test`, `QUnit.test` or `suite.test`
**Types and object-oriented programming**

- [x] TY01 Class: `class`
- [x] TY02 Abstract class: `abstract class` → `class`
- [x] TY05 Interface / protocol: `interface`
- [ ] TY06 Interface members: `P_Iface.p_im` has no symbol; only `Impl.p_im` is indexed
- [~] TY07 Trait / mixin: mixin factory and method are indexed, but the method has no mixin owner
- [x] TY08 Enum: `enum`
- [ ] TY09 Enum members: `find_symbol("Red")` returns no symbol
- [x] TY11 Nested / inner class: `Inner` is indexed with `Outer` as parent
- [~] TY12 Anonymous class: class expression: methods have no parent
- [x] TY15 Type alias: `type` alias
- [x] TY16 Module / namespace / package: file module plus `namespace`
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: `#p_priv` and `static` fields
- [x] DA02 Constructor-promoted field: `constructor(private x)` / `readonly x` → `field`
- [x] DA03 Constant (module or global): module-level `const X = 1` → `constant`
- [x] DA04 Global / module-level variable: module-level `let`/`var` → `variable`
- [x] DA05 Local variable: `let`, `const` and `var` inside a function are `variable`s of it; not a `catch` parameter
- [~] DA06 Parameter: a parameter is a `variable` of its function or method; not a destructured one, nor one of a callback without a symbol
**Relations**

- [x] RE01 Calls: `p_m2` → `p_m`
- [x] RE02 Constructor call: `new P_Base(1)` → `calls P_Base`
- [x] RE03 Super / base constructor call: `super(…)` gives `calls Base` for the base a class declaration names; none for a mixin call or inside a class expression
- [x] RE04 Imports: `import` and `require` → `imports`; a relative path keeps its whole repository path, and a URL is external
- [x] RE05 Class extends class: `P_Sub` extends `P_Base`
- [x] RE06 Implements interface / trait: `P_Sub` implements `P_Iface`
- [x] RE07 Interface extends interface / supertrait: `P_Iface` extends `P_Ext`
- [x] RE08 Decorator / annotation / attribute: `@f`, `@x.f` and `@f(…)` give `calls f` from the decorated class, field or method (a parameter's from its method)
- [~] RE10 Cross-language HTTP link: `fetch`, `axios.<method>`, `$.ajax`/`$.get`/`$.post`, `xhr.open("GET", "/x")` and Express routes; other frameworks are not read
**Search and lookup**

- [x] SE01 Find a definition: `list_symbols`
- [x] SE02 Callers and callees: `find_callers p_top`
- [x] SE03 Every use: references through `import`
- [x] SE04 Blast radius and context: `build_context_pack`, `impact_analysis` and `find_tests`, with the tests that `test()` and `it()` declare
- [ ] SE05 Exact text in strings: exact-phrase query finds no literal string in the indexed TSX fixture
**Code quality**

- [x] QU01 Dead code: unused function and class reported
- [x] QU02 Repeated code: every function and method, assigned functions and tests included (`tests/duplicates.rs`)
**Structure**

- [x] ST01 Import graph: edge `main.js → lib.js`, no external
- [x] ST02 File outline: `get_file_skeleton(src/audit.tsx)` returned declarations with collapsed bodies
- [x] ST03 Declared dependencies: `package.json` counted

**Not applicable:**

- — FN06 Destructor / finalizer: JS/TS has no destructor / finalizer
- — FN07 Operator overload: JS/TS has no operator overload
- — TY03 Struct: JS/TS has no struct
- — TY04 Union: JS/TS has no union
- — TY10 Record / data class: JS/TS has no record / data class
- — TY13 Partial class: JS/TS has no partial class
- — TY14 Singleton / companion object: JS/TS has no singleton / companion object
- — DA07 Macro / preprocessor define: JS/TS has no macro / preprocessor define
- — RE09 Struct / type embedding: JS/TS has no struct / type embedding

Markup features (MK) do not apply to code languages.

## Java (`java`)

Done 28 · Partial 5 · Not done 7 · Not verified 0 · Not applicable 15

**Functions and methods**

- [ ] FN03 Lambda or closure assigned to a name: lambda `r` has no symbol
- [x] FN04 Method: `method`
- [x] FN05 Constructor: constructor as `method`
- [x] FN08 Abstract / pure virtual method: abstract `p_am`
- [x] FN10 Overloads kept apart: two `p_m` rows
- [ ] FN11 Function assigned to a member: `this.f = () -> …` gives no symbol for the function; its calls belong to the function or file around it
- [ ] FN12 Test declared by a call: `dynamicTest("adds", () -> …)` declares no test; its calls belong to the function or file around it
**Types and object-oriented programming**

- [x] TY01 Class: `class`
- [x] TY02 Abstract class: `abstract static class` → `class`
- [x] TY05 Interface / protocol: `interface`
- [x] TY06 Interface members: `p_im` in interface
- [x] TY08 Enum: `enum`
- [x] TY09 Enum members: enum constants as `field`
- [x] TY10 Record / data class: `record` is a `class`; each component is its implicit accessor `method`
- [x] TY11 Nested / inner class: static and inner
- [~] TY12 Anonymous class: method inside a method → enclosing class; field initializer → no symbol
- [~] TY16 Module / namespace / package: `package` has no symbol
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: `field`
- [~] DA03 Constant (module or global): `static final` is a `field`
- [ ] DA05 Local variable: lambda local not indexed
- [ ] DA06 Parameter: parameter not indexed
**Relations**

- [x] RE01 Calls: `p_use` → `p_m`
- [x] RE02 Constructor call: `new P_Box(1)` → `calls P_Box`
- [x] RE03 Super / base constructor call: `this(…)` and `super(…)` give `calls` restricted to a constructor declared in the enclosing class or its superclass; `super()` without `extends` (`Object`) or on a JDK-imported superclass is external
- [x] RE04 Imports: `import java.util.List` → `imports`
- [x] RE05 Class extends class: `extends P_Base` (ambiguous: same-name file module)
- [x] RE06 Implements interface / trait: `implements P_Iface` (ambiguous: same-name file module)
- [x] RE07 Interface extends interface / supertrait: `interface B extends A` → `extends`, to an `interface` only
- [x] RE08 Decorator / annotation / attribute: `@Entity` → `references Entity`, to an annotation type only
- [~] RE10 Cross-language HTTP link: Spring `@GetMapping` family and `@RequestMapping` (class prefix); JAX-RS `@GET` with `@Path`; Retrofit `@GET("/x")` (a use; a path without a leading slash is skipped); MockMvc `get("/x")`
**Search and lookup**

- [x] SE01 Find a definition: `list_symbols`
- [x] SE02 Callers and callees: `find_calls`
- [x] SE03 Every use: references to `p_helper`
- [x] SE04 Blast radius and context: `build_context_pack`
- [ ] SE05 Exact text in strings: literal not collected
**Code quality**

- [~] QU01 Dead code: only types: `P_UnusedK` reported, `p_unused` method skipped
- [ ] QU02 Repeated code: listed under `unsupported_languages`
**Structure**

- [x] ST01 Import graph: `get_dependency_graph`
- [x] ST02 File outline: `get_file_skeleton` returned the top-level interface/class outline
- [x] ST03 Declared dependencies: Status lists Maven POMs, Groovy Gradle scripts and version catalogs.

**Not applicable:**

- — FN01 Top-level function: no free functions
- — FN02 Nested function: no nested named functions
- — FN06 Destructor / finalizer: Java has no destructor / finalizer
- — FN07 Operator overload: Java has no operator overload
- — FN09 Property accessors (get/set): getters are ordinary methods
- — TY03 Struct: Java has no struct
- — TY04 Union: Java has no union
- — TY07 Trait / mixin: Java has no trait / mixin
- — TY13 Partial class: Java has no partial class
- — TY14 Singleton / companion object: Java has no singleton / companion object
- — TY15 Type alias: Java has no type alias
- — DA02 Constructor-promoted field: Java has no constructor-promoted field
- — DA04 Global / module-level variable: Java has no global / module-level variable
- — DA07 Macro / preprocessor define: Java has no macro / preprocessor define
- — RE09 Struct / type embedding: Java has no struct / type embedding

Markup features (MK) do not apply to code languages.

## Kotlin (`kotlin`)

Done 31 · Partial 9 · Not done 8 · Not verified 0 · Not applicable 7

**Functions and methods**

- [x] FN01 Top-level function: `function`
- [x] FN02 Nested function: `inner` is indexed as a function whose `parent` is the enclosing function or method
- [ ] FN03 Lambda or closure assigned to a name: `val f = { … }` has no symbol
- [x] FN04 Method: extension `String.p_ext` → `method`
- [ ] FN05 Constructor: secondary constructor has no symbol
- [x] FN07 Operator overload: `operator fun plus`
- [x] FN08 Abstract / pure virtual method: `abstract fun p_am`
- [x] FN09 Property accessors (get/set): one `field`
- [x] FN10 Overloads kept apart: two `p_ov` rows
- [ ] FN11 Function assigned to a member: `s.f = { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] FN12 Test declared by a call: `test("adds") { … }` in a `FunSpec({ … })` declares no test, and the call inside it was not found
**Types and object-oriented programming**

- [x] TY01 Class: `class`
- [x] TY02 Abstract class: `abstract class` → `class`
- [x] TY05 Interface / protocol: `interface`
- [x] TY06 Interface members: `fun p_im()` in interface
- [~] TY08 Enum: `enum class` is a `class`
- [x] TY09 Enum members: entries as `field`
- [x] TY10 Record / data class: `data class` → `class`; `val` parameter → `field`
- [x] TY11 Nested / inner class: `P_Nested`, `P_In`
- [~] TY12 Anonymous class: `object : P_Abs()` gives no class; its function has no parent
- [~] TY14 Singleton / companion object: `companion object` has no symbol; `P_COMP` is a `field` of the outer class
- [x] TY15 Type alias: `typealias` is a `type_alias`
- [x] TY16 Module / namespace / package: `package` module
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: `var p_prop`
- [x] DA02 Constructor-promoted field: `val p_promo` → `field`
- [~] DA03 Constant (module or global): top-level `const val` is a `constant`; inside a companion or object it is a `field`
- [x] DA04 Global / module-level variable: top-level `val`/`var` is a `variable`, each name of `val (a, b) = …` too; an extension property `val T.p` is a `field` of `T`
- [ ] DA05 Local variable: `find_symbol(local)` returns no symbol (MCT probe)
- [ ] DA06 Parameter: `find_symbol(input)` returns no symbol (MCT probe)
**Relations**

- [x] RE01 Calls: `useIt` calls `mx`
- [x] RE02 Constructor call: both `P_Sub()` and `P_Sub(1)` are calls; `object : P_Abs()` calls `P_Abs` from the enclosing function
- [~] RE03 Super / base constructor call: `: Base(4)` in a class or object header, and `constructor(…) : super(…)` when the header names one supertype without `()`, give `calls Base` from the class (a constructor is no symbol), restricted to a class; `super()` with no supertype is external (`Any`). None for `this(…)` (the class calling itself) or for `super(…)` with several supertypes
- [~] RE04 Imports: alias `as mx` also appears as an external import
- [x] RE05 Class extends class: `P_Sub` extends `P_Base`
- [x] RE06 Implements interface / trait: `P_Sub` implements `P_Iface`
- [x] RE07 Interface extends interface / supertrait: `interface B : A` → `extends`, to an `interface` only
- [x] RE08 Decorator / annotation / attribute: `@Marker` → `references Marker`, to a class only
- [~] RE10 Cross-language HTTP link: Spring mappings with the class prefix; Retrofit `@GET("/x")` is a use (a path without a leading slash is skipped); Ktor `get("/x") { }` has no named handler
**Search and lookup**

- [x] SE01 Find a definition: `list_symbols`
- [x] SE02 Callers and callees: `useIt` calls `mx`
- [x] SE03 Every use: references to `p_helper`
- [x] SE04 Blast radius and context: `build_context_pack(outer)` returned the nested callee
- [ ] SE05 Exact text in strings: literal not collected
**Code quality**

- [x] QU01 Dead code: top-level function and class reported
- [ ] QU02 Repeated code: listed under `unsupported_languages`
**Structure**

- [~] ST01 Import graph: alias import adds a false external entry
- [x] ST02 File outline: `get_file_skeleton` returned top-level declarations and nested function
- [x] ST03 Declared dependencies: Status lists Kotlin Gradle scripts. Shared catalogs appear under Java.

**Not applicable:**

- — FN06 Destructor / finalizer: Kotlin has no destructor / finalizer
- — TY03 Struct: Kotlin has no struct
- — TY04 Union: Kotlin has no union
- — TY07 Trait / mixin: Kotlin has no trait / mixin
- — TY13 Partial class: Kotlin has no partial class
- — DA07 Macro / preprocessor define: Kotlin has no macro / preprocessor define
- — RE09 Struct / type embedding: Kotlin has no struct / type embedding

Markup features (MK) do not apply to code languages.

## C# (`csharp`)

Done 29 · Partial 11 · Not done 8 · Not verified 0 · Not applicable 7

**Functions and methods**

- [~] FN02 Nested function: local function is indexed with `parent=None` (MCT probe)
- [ ] FN03 Lambda or closure assigned to a name: `Func<int,int> f` has no symbol (MCT probe)
- [x] FN04 Method: methods as `method`
- [x] FN05 Constructor: constructor `P_Base`
- [x] FN06 Destructor / finalizer: `~P_Base`
- [x] FN07 Operator overload: `operator +`
- [x] FN08 Abstract / pure virtual method: `abstract P_Am`
- [x] FN09 Property accessors (get/set): property `P_Prop` as `field`
- [x] FN10 Overloads kept apart: two `P_Ov` rows
- [ ] FN11 Function assigned to a member: `s.F = () => …` gives no symbol for the function; its calls belong to the function or file around it
**Types and object-oriented programming**

- [x] TY01 Class: `class`
- [x] TY02 Abstract class: abstract class → `class`
- [x] TY03 Struct: `struct`
- [x] TY04 Union: `union` (C# 15) is indexed as a `struct` with its members; its cases are type references
- [x] TY05 Interface / protocol: `interface`
- [x] TY06 Interface members: methods as `method`
- [x] TY08 Enum: `enum`
- [x] TY09 Enum members: members as `constant`
- [~] TY10 Record / data class: `record` is a `class`; `P_Comp` has no symbol
- [x] TY11 Nested / inner class: parent is the outer class
- [ ] TY12 Anonymous class: anonymous type `new { X = 1 }` has no symbol
- [x] TY13 Partial class: one row per declaration
- [~] TY15 Type alias: `delegate` → `type_alias`; `using` alias emits imports
- [x] TY16 Module / namespace / package: `namespace P.Ns` → `module`
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: fields, properties and events as `field`
- [ ] DA02 Constructor-promoted field: record positional parameter has no symbol
- [~] DA03 Constant (module or global): `const` is a `field`
- [ ] DA05 Local variable: `find_symbol(local)` returns no symbol (MCT probe)
- [ ] DA06 Parameter: `find_symbol(input)` returns no symbol (MCT probe)
**Relations**

- [x] RE01 Calls: `Go` → `P_HelperFn`; `P_Use` → `P_M`
- [~] RE02 Constructor call: `new Outer()` is indexed but resolves ambiguously to the class and constructor
- [x] RE03 Super / base constructor call: `: this(…)` and `: base(…)` give `calls` restricted to a constructor declared in the enclosing type or in the base list's first entry; `: base()` with no base list (`object`) is external
- [x] RE04 Imports: `using System;` parsed as an import relation (MCT probe)
- [~] RE05 Class extends class: heuristic; ambiguous when a constructor shares the class name
- [~] RE06 Implements interface / trait: heuristic: `IP_Iface` → `implements`
- [x] RE07 Interface extends interface / supertrait: `IP_Iface2 : IP_Ext2` → `extends`
- [x] RE08 Decorator / annotation / attribute: `references XAttribute`
- [~] RE10 Cross-language HTTP link: ASP.NET `[HttpGet]` with `[Route]` prefix, minimal-API `MapGet`, `HttpClient.GetAsync`, Refit `[Get("/x")]` (a path without a leading slash is skipped); `[controller]` tokens skipped
**Search and lookup**

- [x] SE01 Find a definition: `list_symbols`
- [x] SE02 Callers and callees: `find_callers P_M`
- [~] SE03 Every use: static class used only as a qualifier gets no reference
- [~] SE04 Blast radius and context: `impact_analysis`, `build_context_pack`: same gaps as references
- [ ] SE05 Exact text in strings: literal not collected
**Code quality**

- [~] QU01 Dead code: methods skipped; unused class reported
- [ ] QU02 Repeated code: listed under `unsupported_languages`
**Structure**

- [x] ST01 Import graph: `get_dependency_graph`
- [x] ST02 File outline: `get_file_skeleton(src/Audit.cs)` returned the top-level outline
- [x] ST03 Declared dependencies: `.csproj` `PackageReference` counted (attribute or `<Version>` element); `Directory.Packages.props` and `packages.config` are not read

**Not applicable:**

- — FN01 Top-level function: methods only; local functions are FN02
- — FN12 Test declared by a call: tests are methods with an attribute
- — TY07 Trait / mixin: C# has no trait / mixin
- — TY14 Singleton / companion object: C# has no singleton / companion object
- — DA04 Global / module-level variable: C# has no global / module-level variable
- — DA07 Macro / preprocessor define: C# has no macro / preprocessor define
- — RE09 Struct / type embedding: C# has no struct / type embedding

Markup features (MK) do not apply to code languages.

## C++ (`cpp`)

Done 26 · Partial 8 · Not done 7 · Not verified 0 · Not applicable 14

**Functions and methods**

- [x] FN01 Top-level function: `p_helper`; namespace functions
- [ ] FN03 Lambda or closure assigned to a name: lambda `l` has no symbol
- [x] FN04 Method: out-of-line member has its class as parent
- [x] FN05 Constructor: constructor `P_Base` as `method`
- [x] FN06 Destructor / finalizer: `~P_Base`
- [x] FN07 Operator overload: `operator+`
- [x] FN08 Abstract / pure virtual method: `= 0` method
- [x] FN10 Overloads kept apart: both `overloaded` definitions are retained (MCT probe)
- [ ] FN11 Function assigned to a member: `s.f = [] { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] FN12 Test declared by a call: `TEST_CASE("adds") { … }` is a syntax error, so the file is rejected
**Types and object-oriented programming**

- [x] TY01 Class: `class`
- [x] TY02 Abstract class: `class`
- [x] TY03 Struct: `struct`
- [~] TY04 Union: `P_U` indexed as `struct`
- [x] TY08 Enum: `enum` and `enum class`
- [x] TY09 Enum members: values as `constant`
- [x] TY11 Nested / inner class: nested `P_Nested`
- [x] TY15 Type alias: `using` and `typedef`
- [x] TY16 Module / namespace / package: `namespace pns` → `module`
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: `p_field` and union members
- [x] DA03 Constant (module or global): `const int P_CONST` → `constant`
- [x] DA04 Global / module-level variable: `p_global` → `variable`
- [ ] DA05 Local variable: `auto l` not indexed
- [ ] DA06 Parameter: `find_symbol(input)` returns no symbol (MCT probe)
- [x] DA07 Macro / preprocessor define: `#define P_MACRO` → `constant`, `#define P_FN(x)` → `function`
**Relations**

- [x] RE01 Calls: `p_use` → `p_helper`
- [~] RE02 Constructor call: `new P_Sub()` gives no relation; `X()` form not exercised
- [~] RE03 Super / base constructor call: `P_Sub() : P_Base()` gives `calls P_Base` when the class and its base are defined in the same file
- [x] RE04 Imports: `#include` → `imports`
- [x] RE05 Class extends class: every base, any access, as `extends`
- [~] RE10 Cross-language HTTP link: cpp-httplib `svr.Get("/x", handler)` and `cli.Get("/x")`; Crow `CROW_ROUTE(app, "/x")(handler)` with `.methods(..)`; Drogon not read
**Search and lookup**

- [x] SE01 Find a definition: `list_symbols`
- [x] SE02 Callers and callees: `find_calls p_use`
- [~] SE03 Every use: `P_St s;` gives no reference
- [~] SE04 Blast radius and context: `impact_analysis`, `build_context_pack`: same gaps as references
- [ ] SE05 Exact text in strings: literal not collected
**Code quality**

- [~] QU01 Dead code: unused function and class reported; declaration-only case not exercised
- [ ] QU02 Repeated code: listed under `unsupported_languages`
**Structure**

- [x] ST01 Import graph: edge `main.cpp → lib.h`, no external
- [x] ST02 File outline: `get_file_skeleton(src/audit.cpp)` returned top-level declarations
- [x] ST03 Declared dependencies: Status lists vcpkg and Conan dependencies.

**Not applicable:**

- — FN02 Nested function: C++ has no nested named functions
- — FN09 Property accessors (get/set): C++ has no property accessors (get/set)
- — TY05 Interface / protocol: C++ has no interface / protocol
- — TY06 Interface members: C++ has no interface members
- — TY07 Trait / mixin: C++ has no trait / mixin
- — TY10 Record / data class: C++ has no record / data class
- — TY12 Anonymous class: C++ has no anonymous class
- — TY13 Partial class: C++ has no partial class
- — TY14 Singleton / companion object: C++ has no singleton / companion object
- — DA02 Constructor-promoted field: C++ has no constructor-promoted field
- — RE06 Implements interface / trait: a base class is `extends`
- — RE07 Interface extends interface / supertrait: C++ has no interface extends interface / supertrait
- — RE08 Decorator / annotation / attribute: C++ has no decorator / annotation / attribute
- — RE09 Struct / type embedding: C++ has no struct / type embedding

Markup features (MK) do not apply to code languages.

## Go (`go`)

Done 25 · Partial 4 · Not done 3 · Not verified 0 · Not applicable 23

**Functions and methods**

- [x] FN01 Top-level function: parent is the package
- [x] FN03 Lambda or closure assigned to a name: package-level `var f = func…` is a `function`; `f := func…` in a function is a `variable`
- [x] FN04 Method: pointer receiver as `method`
- [ ] FN11 Function assigned to a member: `s.f = func() { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] FN12 Test declared by a call: `t.Run("adds", func…)` has no symbol; its calls belong to the `Test…` function around it
**Types and object-oriented programming**

- [x] TY03 Struct: `struct`
- [x] TY05 Interface / protocol: `interface`
- [x] TY06 Interface members: `P_Im` in interface
- [x] TY15 Type alias: both alias forms
- [~] TY16 Module / namespace / package: package `module` and file module; same name only when the file is named after the package
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: each named struct field is a `field` of the struct
- [x] DA03 Constant (module or global): package-level `const` → `constant`
- [x] DA04 Global / module-level variable: package-level `var` → `variable`
- [x] DA05 Local variable: `:=`, `var`, `range`, `select` and type-switch names are a `variable` owned by the function
- [x] DA06 Parameter: each named parameter is a `variable` owned by the function
**Relations**

- [x] RE01 Calls: `main.go` calls `lib.P_Helper`
- [x] RE02 Constructor call: composite literal `T{}` gives `references T`
- [x] RE04 Imports: `import "lib"` → edge
- [ ] RE06 Implements interface / trait: structural; no relation
- [x] RE07 Interface extends interface / supertrait: an embedded interface gives `extends`
- [x] RE09 Struct / type embedding: embedded `P_Embedded` gives `extends`
- [~] RE10 Cross-language HTTP link: `HandleFunc("GET /x", h)`, gin/echo/fiber/chi `r.GET`, `httptest.NewRequest`, `http.Get`/`Post`/`Head` with an absolute URL to this machine
**Search and lookup**

- [x] SE01 Find a definition: `list_symbols`
- [x] SE02 Callers and callees: `main.go` calls `P_Helper`
- [~] SE03 Every use: constants, variables, functions and types, qualified or not; a method value (`x.M` not called), a receiver type and a dot-imported name get no resolved reference
- [x] SE04 Blast radius and context: `build_context_pack(P_Helper)` returned the cross-file caller
- [x] SE05 Exact text in strings: a `"quoted"` query finds string literals with file and line
**Code quality**

- [~] QU01 Dead code: `init` and types used only in declarations are not reported; a method set used only through an interface is not checked
- [x] QU02 Repeated code: `CartTotal` and `OrderTotal` form a candidate group; listed as supported by `duplicates`
**Structure**

- [x] ST01 Import graph: `get_dependency_graph`: with a `go.mod`, every package of the project that is imported; one of several files is a directory node
- [x] ST02 File outline: braces collapsed
- [x] ST03 Declared dependencies: `go.mod` counted

**Not applicable:**

- — FN02 Nested function: Go has no nested function
- — FN05 Constructor: no constructor keyword; `NewX` is a function
- — FN06 Destructor / finalizer: Go has no destructor / finalizer
- — FN07 Operator overload: Go has no operator overload
- — FN08 Abstract / pure virtual method: Go has no abstract / pure virtual method
- — FN09 Property accessors (get/set): Go has no property accessors (get/set)
- — FN10 Overloads kept apart: Go has no overloads kept apart
- — TY01 Class: Go has no class
- — TY02 Abstract class: Go has no abstract class
- — TY04 Union: Go has no union
- — TY07 Trait / mixin: Go has no trait / mixin
- — TY08 Enum: Go has no enum
- — TY09 Enum members: Go has no enum members
- — TY10 Record / data class: Go has no record / data class
- — TY11 Nested / inner class: Go has no nested / inner class
- — TY12 Anonymous class: Go has no anonymous class
- — TY13 Partial class: Go has no partial class
- — TY14 Singleton / companion object: Go has no singleton / companion object
- — DA02 Constructor-promoted field: Go has no constructor-promoted field
- — DA07 Macro / preprocessor define: Go has no macro / preprocessor define
- — RE03 Super / base constructor call: Go has no super / base constructor call
- — RE05 Class extends class: Go has no class extends class
- — RE08 Decorator / annotation / attribute: Go has no decorator / annotation / attribute

Markup features (MK) do not apply to code languages.

## PHP (`php`)

Done 30 · Partial 5 · Not done 8 · Not verified 0 · Not applicable 12

**Functions and methods**

- [x] FN01 Top-level function: `function`
- [~] FN02 Nested function: named `nestedNamed` is indexed with no parent association
- [x] FN03 Lambda or closure assigned to a name: `$f = function` → `function`
- [x] FN04 Method: `method`
- [x] FN05 Constructor: `__construct`
- [x] FN06 Destructor / finalizer: `__destruct`
- [x] FN08 Abstract / pure virtual method: abstract `p_am`
- [ ] FN11 Function assigned to a member: `$o->f = function () { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] FN12 Test declared by a call: `test('adds', function () { … })` declares no test; its calls belong to the function or file around it
**Types and object-oriented programming**

- [x] TY01 Class: `class`
- [x] TY02 Abstract class: `abstract class` → `class`
- [x] TY05 Interface / protocol: `interface`
- [x] TY06 Interface members: interface method
- [x] TY07 Trait / mixin: `trait` with its methods
- [x] TY08 Enum: `enum`
- [x] TY09 Enum members: `case` as `field`
- — TY11 Nested / inner class: PHP has no nested class syntax; the [nested-class RFC was declined](https://wiki.php.net/rfc/short-and-inner-classes)
- [~] TY12 Anonymous class: `new class {}` gives no class or member symbols, except an anonymous Laravel `Migration` (`up`/`down` as methods of the file module)
- [~] TY16 Module / namespace / package: `namespace` is not a symbol
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: property `$prop`
- [x] DA02 Constructor-promoted field: promoted parameter → `field`
- [x] DA03 Constant (module or global): `const` top-level and in classes
- [ ] DA04 Global / module-level variable: `$p_glob = …` has no symbol
- [ ] DA05 Local variable: `find_symbol(local)` returns no symbol (MCT probe)
- [ ] DA06 Parameter: `find_symbol(input)` returns no symbol (MCT probe)
**Relations**

- [x] RE01 Calls: `p_am` → `__construct`
- [x] RE02 Constructor call: `new Box()` produces `calls Box` (MCT probe)
- [x] RE03 Super / base constructor call: `parent::__construct()` → `calls __construct`
- [x] RE04 Imports: `require_once 'lib.php'` → `imports`
- [x] RE05 Class extends class: `P_Sub` extends `P_Base`
- [x] RE06 Implements interface / trait: `implements` for interface and trait
- [x] RE07 Interface extends interface / supertrait: `ChildContract` extends `Contract` (MCT probe)
- [x] RE08 Decorator / annotation / attribute: `#[Attr]` → `references`
- [~] RE10 Cross-language HTTP link: Symfony `#[Route]`, Laravel test `$this->getJson`, Guzzle `$client->get`; Laravel `Route::get` is in another file
**Search and lookup**

- [x] SE01 Find a definition: `list_symbols`
- [x] SE02 Callers and callees: `find_calls p_am`
- [x] SE03 Every use: references to `p_helper`
- [x] SE04 Blast radius and context: `build_context_pack`
- [ ] SE05 Exact text in strings: literal not collected
**Code quality**

- [x] QU01 Dead code: function and class reported
- [ ] QU02 Repeated code: listed under `unsupported_languages`
**Structure**

- [x] ST01 Import graph: edge `main.php → lib.php` for `'lib.php'`, `"lib.php"` and `("lib.php")`, no external
- [x] ST02 File outline: `get_file_skeleton(src/audit.php)` returned declarations and collapsed bodies
- [x] ST03 Declared dependencies: `composer.json` `require` counted; the `php` platform entry is skipped

**Not applicable:**

- — FN07 Operator overload: PHP has no operator overload
- — FN09 Property accessors (get/set): PHP has no property accessors (get/set)
- — FN10 Overloads kept apart: PHP has no overloads kept apart
- — TY03 Struct: PHP has no struct
- — TY04 Union: PHP has no union
- — TY10 Record / data class: PHP has no record / data class
- — TY13 Partial class: PHP has no partial class
- — TY14 Singleton / companion object: PHP has no singleton / companion object
- — TY15 Type alias: PHP has no type alias
- — DA07 Macro / preprocessor define: `define()` stays a call by decision
- — RE09 Struct / type embedding: PHP has no struct / type embedding

Markup features (MK) do not apply to code languages.

## Lua (`lua`)

Done 16 · Partial 7 · Not done 4 · Not verified 0 · Not applicable 28

**Functions and methods**

- [x] FN01 Top-level function: `function`
- [~] FN02 Nested function: `nested` is indexed and callable, but has no parent association
- [x] FN03 Lambda or closure assigned to a name: `local p_lam = function`
- [x] FN04 Method: `M.p_mod` and `M:p_meth` as `method`
- [x] FN07 Operator overload: `Vec.__add = function(a, b)` → `method` of `Vec`
- [x] FN11 Function assigned to a member: `T.f = function` and `{ f = function }` are `method`s of the table, with their own calls
- [ ] FN12 Test declared by a call: `it("adds", function() … end)` declares no test; its calls belong to the function or file around it
**Types and object-oriented programming**

- [~] TY01 Class: a file-level table becomes `class` once `T.__index = T` or `setmetatable({}, { __index = Base })` wires it; a nested table (`W.Widget.__index = W.Widget`) stays `module`
- [x] TY16 Module / namespace / package: file `module` and table `module`
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: a file-level `M.x = …` and the first `self.x = …` in a colon method `T:m()` → `field` of `M` / `T`
- [x] DA04 Global / module-level variable: globals and top-level `local` → `variable`, `<const>` → `constant`
- [x] DA05 Local variable: `local_value` is indexed under `method`
- [ ] DA06 Parameter: `find_symbol(input)` returns no symbol (MCT probe)
**Relations**

- [x] RE01 Calls: `p_top` → `p_local`, `p_mod`; `f(a)(b)` and `t[f(x)] = v` call `f`
- [x] RE04 Imports: `require("lib")` → edge
- [x] RE05 Class extends class: `Child` extends `Base` via `setmetatable` (MCT probe)
- [~] RE10 Cross-language HTTP link: Lapis `app:get("/x", handler)`, `ngx.location.capture` and lua-resty-http `request_uri("http://localhost/x")`
**Search and lookup**

- [x] SE01 Find a definition: `list_symbols`
- [x] SE02 Callers and callees: `find_calls`
- [~] SE03 Every use: `find_references`: a nested table class (`W.Widget`) used only as a qualifier (`W.Widget.make()`) gets no reference; the call to `make` resolves
- [~] SE04 Blast radius and context: `impact_analysis`, `build_context_pack`: same gaps as references
- [ ] SE05 Exact text in strings: literal not collected
**Code quality**

- [~] QU01 Dead code: free functions are candidates; table methods not exercised
- [x] QU02 Repeated code: listed as supported by `duplicates` (group not exercised)
**Structure**

- [x] ST01 Import graph: edge `main → lib`, no external
- [~] ST02 File outline: declaration line and placeholder; one-line function shown whole
- [x] ST03 Declared dependencies: `.rockspec` `dependencies` counted; the `lua` interpreter entry is skipped

**Not applicable:**

- — FN05 Constructor: no constructor keyword
- — FN06 Destructor / finalizer: Lua has no destructor / finalizer
- — FN08 Abstract / pure virtual method: Lua has no abstract / pure virtual method
- — FN09 Property accessors (get/set): Lua has no property accessors (get/set)
- — FN10 Overloads kept apart: Lua has no overloads kept apart
- — TY02 Abstract class: Lua has no abstract class
- — TY03 Struct: Lua has no struct
- — TY04 Union: Lua has no union
- — TY05 Interface / protocol: Lua has no interface / protocol
- — TY06 Interface members: Lua has no interface members
- — TY07 Trait / mixin: Lua has no trait / mixin
- — TY08 Enum: Lua has no enum
- — TY09 Enum members: Lua has no enum members
- — TY10 Record / data class: Lua has no record / data class
- — TY11 Nested / inner class: Lua has no nested / inner class
- — TY12 Anonymous class: Lua has no anonymous class
- — TY13 Partial class: Lua has no partial class
- — TY14 Singleton / companion object: Lua has no singleton / companion object
- — TY15 Type alias: Lua has no type alias
- — DA02 Constructor-promoted field: Lua has no constructor-promoted field
- — DA03 Constant (module or global): no `const` keyword
- — DA07 Macro / preprocessor define: Lua has no macro / preprocessor define
- — RE02 Constructor call: Lua has no constructor call
- — RE03 Super / base constructor call: Lua has no super / base constructor call
- — RE06 Implements interface / trait: Lua has no implements interface / trait
- — RE07 Interface extends interface / supertrait: Lua has no interface extends interface / supertrait
- — RE08 Decorator / annotation / attribute: Lua has no decorator / annotation / attribute
- — RE09 Struct / type embedding: Lua has no struct / type embedding

Markup features (MK) do not apply to code languages.

## GDScript (gdscript)

Done 33 · Partial 0 · Not done 1 · Not verified 0 · Not applicable 21

**Functions and methods**

- [x] FN03 Lambda or closure assigned to a name: `var f := func(..)`, `const F = func(..)` and `f = func(..)` give a function owned by the enclosing scope. An anonymous lambda passed as an argument stays part of its callable.
- [x] FN04 Method: Instance and static methods are owned by the script or inner class.
- [x] FN05 Constructor: `_init` is a method.
- [x] FN08 Abstract / pure virtual method: Bodyless methods have declaration details marked abstract.
- [x] FN09 Property accessors (get/set): Accessor blocks and named getter/setter bindings share the property symbol.
- [ ] FN11 Function assigned to a member: `self.f = func(): …` gives no symbol for the function; its calls belong to the function or file around it

**Types and object-oriented programming**

- [x] TY01 Class: Named and implicit script classes are indexed as classes.
- [x] TY02 Abstract class: `@abstract` script classes are indexed as classes.
- [x] TY08 Enum: Named enums are indexed. An unnamed enum is not a symbol: its entries are constants of the class.
- [x] TY09 Enum members: Enum entries are constants owned by their enum, or by the class for an unnamed enum.
- [x] TY11 Nested / inner class: Inner classes preserve their class parent.
- [x] TY14 Singleton / companion object: Autoloads from `project.godot` are indexed and extend their script's class, so `GameState.f()` resolves to the script's method. An autoload whose script declares another `class_name` does not reach its members. Names resolve inside the nearest `project.godot`.
- [x] TY16 Module / namespace / package: A module identifies each script file.

**Fields, constants and variables**

- [x] DA01 Field / instance attribute: Regular, exported, onready and static member variables are fields. Signals also use field symbols.
- [x] DA03 Constant (module or global): Constants are indexed under their script, class or callable.
- [x] DA05 Local variable: Local declarations, loop variables and match bindings are variables.
- [x] DA06 Parameter: Callable, signal and setter parameters are indexed.

**Relations**

- [x] RE01 Calls: Local, typed, `:=`-inferred, self, super, inherited bare and preloaded-script calls carry evidence. A PascalCase receiver (a `class_name` global, an autoload or an engine class) is the call's qualifier. Untyped values stay ambiguous.
- [x] RE02 Constructor call: `X.new()` calls `_init` of X, also through a preload constant. A computed constructor is unresolved.
- [x] RE03 Super / base constructor call: An explicit super() in _init links to the base constructor.
- [x] RE04 Imports: Literal `preload`/`load` paths, `extends "x.gd"`, `.tscn`/`.tres` `ext_resource` lines and `project.godot` autoloads and main scene import the file. A `uid://` finds the scene or resource that declares it; a script's uid stays unresolved. A computed path is skipped.
- [x] RE05 Class extends class: A named base links to its class. `extends "x.gd"` links to the script's class and imports the file; members are not inherited through it when that script declares `class_name`.
- [x] RE08 Decorator / annotation / attribute: Annotations are recorded as references.
- [x] RE10 Cross-language HTTP link: `HTTPRequest.request` with a literal URL to this machine, or a constant holding one, and a known method is a use linked to the server handler.

**Search and lookup**

- [x] SE01 Find a definition: Definitions appear through the shared query tools.
- [x] SE02 Callers and callees: `find_callers` and `find_calls` list calls in both directions, including editor signal connections in `.tscn` scenes. An untyped receiver stays ambiguous.
- [x] SE03 Every use: Identifier, member, signal and annotation uses are references. Scenes, resources, autoloads and preloads reference the scripts they use.
- [x] SE04 Blast radius and context: `impact_analysis` and `build_context_pack` include callers, references and GUT tests (`test_*.gd`, `tests/`).
- [x] SE05 Exact text in strings: Prose string literals are available for exact text search.

**Code quality**

- [x] QU01 Dead code: A class used only by a scene, a resource, an autoload or a preload is not reported. Engine callbacks such as `_ready` are methods, which dead code does not check.
- [x] QU02 Repeated code: The shared token registry includes GDScript.

**Structure**

- [x] ST01 Import graph: Literal script, scene and resource paths resolve within the Godot project (`res://` or relative), with no false externals. A computed load is outside the graph.
- [x] ST02 File outline: The script class members and nested class headers appear with bodies collapsed.
- [x] ST03 Declared dependencies: `get_indexing_status` lists the editor plugins `project.godot` enables. Godot declares no package versions.

**Not applicable:**

- — FN01 Top-level function: GDScript files are classes and their top-level functions are methods.
- — FN02 Nested function: Nested callable declarations use lambda syntax (FN03).
- — FN06 Destructor / finalizer: No destructor declaration. Engine lifecycle callbacks are methods.
- — FN07 Operator overload: No user-defined operator overload declarations.
- — FN10 Overloads kept apart: Methods cannot be overloaded by signature.
- — FN12 Test declared by a call: tests are functions
- — TY03 Struct: No struct declaration.
- — TY04 Union: No union declaration.
- — TY05 Interface / protocol: No interface declaration.
- — TY06 Interface members: No interface members.
- — TY07 Trait / mixin: No trait declaration.
- — TY10 Record / data class: No dedicated record or data-class declaration.
- — TY12 Anonymous class: No anonymous class expression.
- — TY13 Partial class: No partial class declaration.
- — TY15 Type alias: No type alias declaration. Preloaded scripts are constants.
- — DA02 Constructor-promoted field: Constructor parameters do not declare fields.
- — DA04 Global / module-level variable: Script-level variables are fields.
- — DA07 Macro / preprocessor define: No macro or preprocessor declarations.
- — RE06 Implements interface / trait: No interface or trait implementation syntax.
- — RE07 Interface extends interface / supertrait: No interface inheritance syntax.
- — RE09 Struct / type embedding: No type embedding declaration.

## Bash (`bash`)

Done 11 · Partial 4 · Not done 3 · Not verified 0 · Not applicable 37

**Functions and methods**

- [x] FN01 Top-level function: `f() {}`
- [x] FN02 Nested function: parent is the outer function
**Types and object-oriented programming**

- [x] TY16 Module / namespace / package: file `module`
**Fields, constants and variables**

- [x] DA03 Constant (module or global): `readonly X=…` and `declare -r X=…` → `constant`
- [x] DA04 Global / module-level variable: `P_GLOBAL` → `variable`
- [ ] DA05 Local variable: `local` is not indexed (by design)
**Relations**

- [x] RE01 Calls: `p_top` → `p_helper`
- [x] RE04 Imports: `source` → edge
- [~] RE10 Cross-language HTTP link: `curl` and `wget` to this machine (use only)
**Search and lookup**

- [x] SE01 Find a definition: `list_symbols`
- [x] SE02 Callers and callees: `main.sh` calls `p_helper`
- [x] SE03 Every use: references to `p_helper`
- [x] SE04 Blast radius and context: `build_context_pack(P_Helper)` returned its caller
- [ ] SE05 Exact text in strings: literal not collected
**Code quality**

- [x] QU01 Dead code: unused function reported
- [ ] QU02 Repeated code: listed under `unsupported_languages`
**Structure**

- [x] ST01 Import graph: edge `main.sh → lib.sh`, no external
- [~] ST02 File outline: `get_file_skeleton`: declaration line only; a one-line function is shown whole, then a placeholder
- — ST03 Declared dependencies: Bash scripts have no package manifest

**Not applicable:**

- — FN03 Lambda or closure assigned to a name: Bash has no lambda or closure assigned to a name
- — FN04 Method: Bash has no method
- — FN05 Constructor: Bash has no constructor
- — FN06 Destructor / finalizer: Bash has no destructor / finalizer
- — FN07 Operator overload: Bash has no operator overload
- — FN08 Abstract / pure virtual method: Bash has no abstract / pure virtual method
- — FN09 Property accessors (get/set): Bash has no property accessors (get/set)
- — FN10 Overloads kept apart: Bash has no overloads kept apart
- — FN11 Function assigned to a member: Bash has no objects
- — FN12 Test declared by a call: Bash has no callbacks
- — TY01 Class: Bash has no class
- — TY02 Abstract class: Bash has no abstract class
- — TY03 Struct: Bash has no struct
- — TY04 Union: Bash has no union
- — TY05 Interface / protocol: Bash has no interface / protocol
- — TY06 Interface members: Bash has no interface members
- — TY07 Trait / mixin: Bash has no trait / mixin
- — TY08 Enum: Bash has no enum
- — TY09 Enum members: Bash has no enum members
- — TY10 Record / data class: Bash has no record / data class
- — TY11 Nested / inner class: Bash has no nested / inner class
- — TY12 Anonymous class: Bash has no anonymous class
- — TY13 Partial class: Bash has no partial class
- — TY14 Singleton / companion object: Bash has no singleton / companion object
- — TY15 Type alias: Bash has no type alias
- — DA01 Field / instance attribute: Bash has no field / instance attribute
- — DA02 Constructor-promoted field: Bash has no constructor-promoted field
- — DA06 Parameter: Bash has no parameter
- — DA07 Macro / preprocessor define: Bash has no macro / preprocessor define
- — RE02 Constructor call: Bash has no constructor call
- — RE03 Super / base constructor call: Bash has no super / base constructor call
- — RE05 Class extends class: Bash has no class extends class
- — RE06 Implements interface / trait: Bash has no implements interface / trait
- — RE07 Interface extends interface / supertrait: Bash has no interface extends interface / supertrait
- — RE08 Decorator / annotation / attribute: Bash has no decorator / annotation / attribute
- — RE09 Struct / type embedding: Bash has no struct / type embedding

Markup features (MK) do not apply to code languages.

## PowerShell (`powershell`)

Done 11 · Partial 4 · Not done 15 · Not verified 0 · Not applicable 25

**Functions and methods**

- [x] FN01 Top-level function: multi-line and one-line `function f { param(...) … }` both parse
- [x] FN02 Nested function: parent is the outer function
- [~] FN03 Lambda or closure assigned to a name: top-level `$f = { … }` is a `variable`
- [ ] FN04 Method: PowerShell classes are not indexed (corpus test)
- [ ] FN05 Constructor: PowerShell classes are not indexed (corpus test)
- [ ] FN09 Property accessors (get/set): PowerShell classes are not indexed (corpus test)
- [ ] FN11 Function assigned to a member: `$o.f = { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] FN12 Test declared by a call: `It "adds" { … }` declares no test; its calls belong to the function or file around it
**Types and object-oriented programming**

- [ ] TY01 Class: corpus test confirms PowerShell classes produce no symbol
- [ ] TY08 Enum: corpus test confirms PowerShell enums produce no symbol
- [ ] TY09 Enum members: no enum symbol means its members are not indexed
- [x] TY16 Module / namespace / package: file `module`
**Fields, constants and variables**

- [ ] DA01 Field / instance attribute: PowerShell class properties are not indexed (corpus test)
- [x] DA04 Global / module-level variable: scope prefixes stripped
- [ ] DA05 Local variable: `find_symbol(local)` returns no symbol (MCT probe)
- [ ] DA06 Parameter: `find_symbol(input)` returns no symbol (MCT probe)
**Relations**

- [x] RE01 Calls: `p_top` → `p_helper`
- [x] RE04 Imports: dot-sourcing → edge
- [ ] RE05 Class extends class: PowerShell classes are not indexed (corpus test)
- [~] RE10 Cross-language HTTP link: `Invoke-RestMethod`/`Invoke-WebRequest` to this machine (use only)
**Search and lookup**

- [x] SE01 Find a definition: `list_symbols`
- [x] SE02 Callers and callees: `find_calls p_top`
- [x] SE03 Every use: references to `p_helper`
- [x] SE04 Blast radius and context: `build_context_pack(P_Helper)` returned its caller
- [ ] SE05 Exact text in strings: literal not collected
**Code quality**

- [x] QU01 Dead code: unused function reported
- [ ] QU02 Repeated code: listed under `unsupported_languages`
**Structure**

- [x] ST01 Import graph: edge `main.ps1 → lib.ps1`, no external
- [~] ST02 File outline: declaration line and placeholder
- [ ] ST03 Declared dependencies: `.psd1` module manifest is not reported by status

**Not applicable:**

- — FN06 Destructor / finalizer: PowerShell has no destructor / finalizer
- — FN07 Operator overload: PowerShell has no operator overload
- — FN08 Abstract / pure virtual method: PowerShell has no abstract / pure virtual method
- — FN10 Overloads kept apart: PowerShell has no overloads kept apart
- — TY02 Abstract class: PowerShell has no abstract class
- — TY03 Struct: PowerShell has no struct
- — TY04 Union: PowerShell has no union
- — TY05 Interface / protocol: PowerShell has no interface / protocol
- — TY06 Interface members: PowerShell has no interface members
- — TY07 Trait / mixin: PowerShell has no trait / mixin
- — TY10 Record / data class: PowerShell has no record / data class
- — TY11 Nested / inner class: PowerShell has no nested / inner class
- — TY12 Anonymous class: PowerShell has no anonymous class
- — TY13 Partial class: PowerShell has no partial class
- — TY14 Singleton / companion object: PowerShell has no singleton / companion object
- — TY15 Type alias: PowerShell has no type alias
- — DA02 Constructor-promoted field: PowerShell has no constructor-promoted field
- — DA03 Constant (module or global): PowerShell has no constant (module or global)
- — DA07 Macro / preprocessor define: PowerShell has no macro / preprocessor define
- — RE02 Constructor call: PowerShell has no constructor call
- — RE03 Super / base constructor call: PowerShell has no super / base constructor call
- — RE06 Implements interface / trait: PowerShell has no implements interface / trait
- — RE07 Interface extends interface / supertrait: PowerShell has no interface extends interface / supertrait
- — RE08 Decorator / annotation / attribute: PowerShell has no decorator / annotation / attribute
- — RE09 Struct / type embedding: PowerShell has no struct / type embedding

Markup features (MK) do not apply to code languages.

## Markup and style languages

### C (`c`)

Done 14 · Partial 1 · Not done 4 · Not verified 7 · Not applicable 29

**Functions and methods**

- [x] FN01 Top-level function: function definition and prototype; `char *f()` and `int (*f(int))(int)` are named by their identifier
**Types and object-oriented programming**

- [x] TY03 Struct: `struct` tag with a body; an untagged struct takes its `typedef` name
- [x] TY04 Union: `union` is indexed as `struct`, with its members
- [x] TY08 Enum: `enum` with a body; an untagged enum takes its `typedef` name
- [x] TY09 Enum members: enumerators as `constant`, parent is the enum
- [x] TY15 Type alias: each `typedef` name is a `type_alias`
- [x] TY16 Module / namespace / package: file `module`; C has no namespaces
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: struct and union members as `field`, parent is the struct
- [x] DA03 Constant (module or global): enumerators and object-like `#define` as `constant`
- [x] DA04 Global / module-level variable: file-scope variable, also `extern` and `static`; a function-pointer variable is a variable
- [ ] DA05 Local variable: local variables are not symbols
- [ ] DA06 Parameter: parameters are not symbols
- [x] DA07 Macro / preprocessor define: `#define NAME` as `constant`, `#define NAME(x)` as `function`
**Relations**

- [x] RE01 Calls: call by name; `obj.f()` and `p->f()` record `f`
- [x] RE04 Imports: `#include "a.h"` and `<a.h>` give `imports` with the path as written
- [ ] RE10 Cross-language HTTP link: no HTTP route detection
**Search and lookup**

- [?] SE01 Find a definition: not verified
- [?] SE02 Callers and callees: not verified
- [?] SE03 Every use: not verified
- [?] SE04 Blast radius and context: not verified
- [x] SE05 Exact text in strings: Exact-phrase search finds prose strings.
**Code quality**

- [?] QU01 Dead code: not verified
- [ ] QU02 Repeated code: no token source for `duplicates`
**Structure**

- [?] ST01 Import graph: not verified
- [?] ST02 File outline: not verified
- [~] ST03 Declared dependencies: vcpkg and Conan dependencies appear under C++.

**Not applicable:**

- — FN02 Nested function: standard C has no nested functions
- — FN03 Lambda or closure assigned to a name: C has no lambda or closure
- — FN04 Method: C has no methods; a function pointer in a struct is a field
- — FN05 Constructor: C has no constructors
- — FN06 Destructor / finalizer: C has no destructors
- — FN07 Operator overload: C has no operator overloading
- — FN08 Abstract / pure virtual method: C has no abstract methods
- — FN09 Property accessors (get/set): C has no property accessors (get/set)
- — FN10 Overloads kept apart: C has no overloads
- — FN11 Function assigned to a member: C has no closures
- — FN12 Test declared by a call: C has no closures
- — TY01 Class: C has no classes
- — TY02 Abstract class: C has no abstract classes
- — TY05 Interface / protocol: C has no interfaces
- — TY06 Interface members: C has no interface members
- — TY07 Trait / mixin: C has no traits or mixins
- — TY10 Record / data class: C has no records or data classes
- — TY11 Nested / inner class: C has no nested classes
- — TY12 Anonymous class: C has no anonymous classes
- — TY13 Partial class: C has no partial classes
- — TY14 Singleton / companion object: C has no singleton or companion object
- — DA02 Constructor-promoted field: C has no constructor-promoted fields
- — RE02 Constructor call: C has no constructors
- — RE03 Super / base constructor call: C has no base constructor call
- — RE05 Class extends class: C has no class inheritance
- — RE06 Implements interface / trait: C has no interfaces to implement
- — RE07 Interface extends interface / supertrait: C has no interface inheritance
- — RE08 Decorator / annotation / attribute: C has no decorators or attributes
- — RE09 Struct / type embedding: C has no struct embedding

Markup features (MK) do not apply to code languages.

## Objective-C (`objc`)

Done 24 · Partial 1 · Not done 8 · Not verified 7 · Not applicable 15

**Functions and methods**

- [x] FN01 Top-level function: C function definitions and prototypes through the C walker
- [ ] FN03 Lambda or closure assigned to a name: a block assigned to a variable is a variable, not a function
- [x] FN04 Method: method named by selector, parent is the class or protocol
- [x] FN08 Abstract / pure virtual method: a method declared in an `@protocol` is a `method` of the protocol
- [x] FN09 Property accessors (get/set): `@property` is one `field`; its accessors are synthesized
- [ ] FN11 Function assigned to a member: `s.f = ^{ … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] FN12 Test declared by a call: `it(@"adds", ^{ … })` declares no test; its calls belong to the function or file around it
**Types and object-oriented programming**

- [x] TY01 Class: `@interface` and `@implementation` give one `class`; an `@implementation` alone (a class private to a `.m` file) declares it
- [x] TY03 Struct: C `struct` through the C walker
- [x] TY04 Union: C `union`, indexed as `struct`
- [x] TY05 Interface / protocol: `@protocol` as `interface`
- [x] TY06 Interface members: protocol methods and properties as `method` and `field`
- [x] TY08 Enum: C `enum`
- [x] TY09 Enum members: enumerators as `constant`
- [x] TY13 Partial class: a category's methods are indexed under the class it extends, with no row of its own
- [x] TY15 Type alias: `typedef` as `type_alias`
- [x] TY16 Module / namespace / package: file `module`
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: `@property` and instance variables as `field` of the class
- [x] DA03 Constant (module or global): enumerators and object-like `#define` as `constant`
- [x] DA04 Global / module-level variable: file-scope C variable
- [ ] DA05 Local variable: local variables are not symbols
- [ ] DA06 Parameter: parameters are not symbols
- [x] DA07 Macro / preprocessor define: `#define` as `constant`, function-like as `function`
**Relations**

- [x] RE01 Calls: message `[o sel:a other:b]` calls `sel:other:`; a C call calls its name
- [x] RE04 Imports: `#import` and `#include` give `imports` with the path as written
- [x] RE05 Class extends class: `@interface A : B` gives `extends B`
- [x] RE06 Implements interface / trait: `@interface A : B <P>` gives `implements P`
- [x] RE07 Interface extends interface / supertrait: `@protocol P <Q>` gives `extends Q`
- [ ] RE08 Decorator / annotation / attribute: `__attribute__` and availability macros are not recorded
- [ ] RE10 Cross-language HTTP link: no HTTP route detection
**Search and lookup**

- [?] SE01 Find a definition: not verified
- [?] SE02 Callers and callees: not verified
- [?] SE03 Every use: not verified
- [?] SE04 Blast radius and context: not verified
- [x] SE05 Exact text in strings: Exact-phrase search finds C and Objective-C prose strings.
**Code quality**

- [?] QU01 Dead code: not verified
- [ ] QU02 Repeated code: no token source for `duplicates`
**Structure**

- [?] ST01 Import graph: not verified
- [?] ST02 File outline: not verified
- [~] ST03 Declared dependencies: CocoaPods and Carthage dependencies appear under Swift.

**Not applicable:**

- — FN02 Nested function: Objective-C has no nested functions
- — FN05 Constructor: `init` is an ordinary method; there is no constructor syntax
- — FN06 Destructor / finalizer: `dealloc` is an ordinary method; there is no destructor syntax
- — FN07 Operator overload: Objective-C has no operator overloading
- — FN10 Overloads kept apart: selectors differ by their keyword parts, so there are no overloads
- — TY02 Abstract class: Objective-C has no abstract classes
- — TY07 Trait / mixin: Objective-C has no traits or mixins; categories are TY13
- — TY10 Record / data class: Objective-C has no records or data classes
- — TY11 Nested / inner class: Objective-C has no nested classes
- — TY12 Anonymous class: Objective-C has no anonymous classes
- — TY14 Singleton / companion object: Objective-C has no singleton or companion object syntax
- — DA02 Constructor-promoted field: Objective-C has no constructor-promoted fields
- — RE02 Constructor call: `[[A alloc] init]` is two messages (RE01)
- — RE03 Super / base constructor call: `[super init]` is a message (RE01)
- — RE09 Struct / type embedding: Objective-C has no struct embedding

Markup features (MK) do not apply to code languages.

## Swift (`swift`)

Done 23 · Partial 5 · Not done 8 · Not verified 10 · Not applicable 9

**Functions and methods**

- [x] FN01 Top-level function: file-scope `func`
- [ ] FN02 Nested function: nested functions are not symbols; their calls belong to the enclosing function
- [~] FN03 Lambda or closure assigned to a name: a closure bound to a file-scope or member name is a symbol; a local one is not
- [x] FN04 Method: functions in a class, struct, enum, actor, protocol or extension are methods of the type
- [x] FN05 Constructor: `init` is a method named `init`
- [x] FN06 Destructor / finalizer: `deinit` is a method named `deinit`
- [?] FN07 Operator overload: not verified
- [x] FN08 Abstract / pure virtual method: protocol requirements are methods of the protocol
- [?] FN09 Property accessors (get/set): not verified
- [?] FN10 Overloads kept apart: not verified
- [ ] FN11 Function assigned to a member: `s.f = { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] FN12 Test declared by a call: `it("adds") { … }` declares no test; its calls belong to the function or file around it
**Types and object-oriented programming**

- [x] TY01 Class: `class` and `actor` as `class`
- [x] TY03 Struct: `struct`
- [x] TY05 Interface / protocol: `protocol` as `interface`
- [x] TY06 Interface members: protocol requirements as `method` and `field`
- [x] TY08 Enum: `enum`
- [x] TY09 Enum members: enum cases as `constant`, each name in `case a, b` its own row
- [x] TY11 Nested / inner class: a type declared in another's body has the outer type as parent
- [~] TY13 Partial class: an extension adds members to its type with the type as parent, but gets no row of its own
- [x] TY15 Type alias: `typealias` as `type_alias`
- [x] TY16 Module / namespace / package: file `module`
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: stored properties as `field` of the type
- [x] DA03 Constant (module or global): file-scope `let` as `constant`
- [x] DA04 Global / module-level variable: file-scope `var` as `variable`
- [ ] DA05 Local variable: local variables are not symbols
- [ ] DA06 Parameter: parameters are not symbols
**Relations**

- [x] RE01 Calls: `f(x)` calls `f`, `a.b(x)` calls `b`
- [x] RE02 Constructor call: `Type(...)` calls the type name
- [~] RE03 Super / base constructor call: `super.init()` records a call to `init`, not to the base type
- [x] RE04 Imports: `import` gives `imports` with the module path as written
- [~] RE05 Class extends class: a superclass is recorded as `implements`: the syntax does not tell it from a protocol
- [~] RE06 Implements interface / trait: conformances give `implements`, owned by the type or by the extended type for an extension
- [x] RE07 Interface extends interface / supertrait: `protocol P: Q` gives `extends Q`
- [ ] RE08 Decorator / annotation / attribute: attributes such as `@objc` and property wrappers are not recorded
- [ ] RE10 Cross-language HTTP link: no HTTP route detection
**Search and lookup**

- [?] SE01 Find a definition: not verified
- [?] SE02 Callers and callees: not verified
- [?] SE03 Every use: not verified
- [?] SE04 Blast radius and context: not verified
- [x] SE05 Exact text in strings: Exact-phrase search finds prose between interpolations.
**Code quality**

- [?] QU01 Dead code: not verified
- [ ] QU02 Repeated code: no token source for `duplicates`
**Structure**

- [?] ST01 Import graph: not verified
- [?] ST02 File outline: not verified
- [x] ST03 Declared dependencies: Status lists SwiftPM, CocoaPods and Carthage dependencies.

**Not applicable:**

- — TY02 Abstract class: Swift has no abstract classes
- — TY04 Union: Swift has no unions
- — TY07 Trait / mixin: Swift has no traits or mixins; protocols are TY05
- — TY10 Record / data class: Swift has no record type; a struct is TY03
- — TY12 Anonymous class: Swift has no anonymous classes
- — TY14 Singleton / companion object: Swift has no companion object syntax
- — DA02 Constructor-promoted field: Swift has no constructor-promoted fields
- — DA07 Macro / preprocessor define: Swift has no macro definitions the parser sees
- — RE09 Struct / type embedding: Swift has no struct embedding

Markup features (MK) do not apply to code languages.

## Ruby (`ruby`)

Done 32 · Partial 2 · Not done 4 · Not verified 0 · Not applicable 17

**Functions and methods**

- [x] FN01 Top-level function: file-scope `def`
- [x] FN02 Nested function: a `def` inside a method is a `function` with that method as parent; its calls are its own (Ruby defines it on the class when the method runs)
- [x] FN03 Lambda or closure assigned to a name: `name = ->(x) {}`, `lambda {}`, `proc {}` and `Proc.new {}` are `function`s of the type, file or method they are bound in, with their parameters; a constant bound to one stays a `constant`
- [x] FN04 Method: `def`, `def self.x`, `def` in `class << self`, `define_method`, `alias` and `alias_method` are methods of the type; a `def` in the block of `X = Struct.new` or `Class.new` is a method of `X`
- [x] FN05 Constructor: `initialize` is a method named `initialize`
- [x] FN07 Operator overload: `def ==(o)` and other operator definitions are methods named by the operator
- [x] FN09 Property accessors (get/set): `attr_accessor :a` gives one `field` row per name, not a getter and a setter
- [ ] FN11 Function assigned to a member: `o.f = -> { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] FN12 Test declared by a call: `it "adds" do … end` declares no test; its calls belong to the function or file around it
**Types and object-oriented programming**

- [x] TY01 Class: `class`
- [x] TY07 Trait / mixin: `module` as `module`, the closest kind, with its methods as members
- [x] TY10 Record / data class: `Struct.new` and `Data.define` assigned to a constant are classes, with the members they are given as fields
- [x] TY11 Nested / inner class: a class declared in another has the outer type as parent
- [x] TY13 Partial class: reopening a class gives a row per `class` block; members keep the class as parent
- [~] TY14 Singleton / companion object: methods of `class << self` keep the enclosing type as parent; the singleton class gets no row
- [x] TY16 Module / namespace / package: file `module`, plus `module` blocks
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: `attr_*`, `@x` and `@@x` set by `=`, `||=` or multiple assignment as `field` of the type; the `@x ||=` cache of a method `x` has no row of its own
- [x] DA03 Constant (module or global): `NAME = value`, `NAME ||= value`, `A, B = …` and `Type::NAME = value` as `constant`
- [x] DA04 Global / module-level variable: `$name = value` as `variable`
- [x] DA05 Local variable: assignments, multiple assignment, `+=`, `for`, block, `rescue => e` and pattern variables are `variable`s of their method; file-scope locals are not symbols
- [x] DA06 Parameter: `a`, `b = 1`, `*rest`, `k:`, `k: 1`, `**opts` and `&blk` are `variable`s of their method; their kinds and defaults are in the method's details
**Relations**

- [x] RE01 Calls: `f(x)`, `a.f(x)`, `map(&:f)` and a bare `f` that no local binds call `f`; default values are included. `a.f = x` calls `f`, not `f=`
- [x] RE02 Constructor call: `Foo.new` calls `Foo`
- [x] RE03 Super / base constructor call: `super` and `super(…)` give `calls super`
- [x] RE04 Imports: `require`, `require_relative`, `load` and `autoload` with a literal path give `imports` of the required file's module (`'lib/cart'` imports `cart`)
- [x] RE05 Class extends class: `class A < B`, `class A < B[7.0]` and `A = Class.new(B)` give `extends B`
- [x] RE06 Implements interface / trait: `include`, `extend` and `prepend` give `implements`
- [ ] RE10 Cross-language HTTP link: no HTTP route detection
**Search and lookup**

- [x] SE01 Find a definition: `find_symbol` finds classes and methods across files, with their parent (`tests/index_integration.rs`)
- [x] SE02 Callers and callees: `find_calls` and `find_callers` across files (`tests/index_integration.rs`, `tests/inheritance.rs`)
- [x] SE03 Every use: `find_references` lists every constant use, `extends`, `implements`, `imports`, aliases and symbols that name a method of the type (`tests/inheritance.rs`, `tests/scope_and_objects.rs`)
- [x] SE04 Blast radius and context: `impact_analysis(audit)` reaches its caller `post` (`omni_tools.rs`)
- [x] SE05 Exact text in strings: `"…"`, `'…'` and heredoc text is collected, cut at each `#{…}`
**Code quality**

- [x] QU01 Dead code: unused functions and classes are reported, ones only used by a bare call, a constant or `method(:x)` are not; methods are never candidates (`tests/unused/`)
- [x] QU02 Repeated code: `RubyTokenSource`: the same method body in two files is one group, different bodies none (`tests/duplicates.rs`)
**Structure**

- [x] ST01 Import graph: `require_relative` resolves to the file next to the requiring one; `require 'a/b'` only to a `b.rb` under `a`; a gem stays unresolved
- [~] ST02 File outline: `get_file_skeleton`: declaration-line fallback, as for Python and Lua (bodies end with `end`, not braces)
- [ ] ST03 Declared dependencies: no manifest the index reads (`Gemfile`, `*.gemspec`)

**Not applicable:**

- — FN06 Destructor / finalizer: Ruby has no destructors
- — FN08 Abstract / pure virtual method: Ruby has no abstract or bodiless methods
- — FN10 Overloads kept apart: Ruby has no overloading; a second `def` of a name replaces the first
- — TY02 Abstract class: Ruby has no abstract classes
- — TY03 Struct: Ruby has no struct keyword; `Struct.new` is TY10
- — TY04 Union: Ruby has no unions
- — TY05 Interface / protocol: Ruby has no interfaces; modules are TY07
- — TY06 Interface members: Ruby has no interfaces
- — TY08 Enum: Ruby has no enum declaration
- — TY09 Enum members: Ruby has no enum declaration
- — TY12 Anonymous class: Ruby has no anonymous class declaration
- — TY15 Type alias: Ruby has no type aliases
- — DA02 Constructor-promoted field: Ruby has no constructor-promoted fields
- — DA07 Macro / preprocessor define: Ruby has no macro definitions
- — RE07 Interface extends interface / supertrait: Ruby has no interfaces; a module including a module is RE06
- — RE08 Decorator / annotation / attribute: Ruby has no decorators or attributes; macros such as `has_many` are calls (RE01)
- — RE09 Struct / type embedding: Ruby has no struct embedding

Markup features (MK) do not apply to code languages.

## Dart (`dart`)

Done 37 · Partial 2 · Not done 4 · Not verified 0 · Not applicable 12

**Functions and methods**

- [x] FN01 Top-level function: top-level `function`
- [x] FN02 Nested function: a local function is a `function` with the function or method around it as parent; its calls are its own (`tests/nested_functions.rs`)
- [x] FN03 Lambda or closure assigned to a name: `final f = (x) => …` and `var f = (x) {…}` are `function`s of the type, file or function they are bound in, with their parameters in details (`tests/nested_functions.rs`, `tests/details.rs`)
- [x] FN04 Method: members of a class, mixin, enum or extension are `method`s of it
- [x] FN05 Constructor: a constructor is a `method` named `Type`; `Type.name` is the member `name` of `Type` and answers to `Type.name` too; factory and `const` constructors included
- [x] FN07 Operator overload: `operator ==` and other operators are `method`s named `operator <op>`
- [x] FN08 Abstract / pure virtual method: an abstract signature (`void f();`, `int get x;`) is a `method`
- [x] FN09 Property accessors (get/set): a getter and a setter are two `method` rows with the same name and parent
- [ ] FN11 Function assigned to a member: `s.f = () { … }` gives no symbol for the function; its calls belong to the function or file around it
- [ ] FN12 Test declared by a call: `test('adds', () { … })` declares no test; its calls belong to the function or file around it
**Types and object-oriented programming**

- [x] TY01 Class: `class`, including `class A = B with C`
- [x] TY02 Abstract class: `abstract class` is a `class`
- [x] TY07 Trait / mixin: `mixin` as `trait`, with its members
- [x] TY08 Enum: `enum`
- [x] TY09 Enum members: enum values as `constant` of the enum
- [~] TY10 Record / data class: an `extension type` is a `class` with its representation field; records are anonymous types and give no symbol
- [x] TY15 Type alias: `typedef` as `type_alias`
- [x] TY16 Module / namespace / package: file `module` row
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: `Type a, b;` and `static const k = 1;` in a type as `field`
- [~] DA02 Constructor-promoted field: the representation field of an `extension type` is a `field`; `this.x` parameters are not (the field is declared separately and indexed)
- [x] DA03 Constant (module or global): top-level `const` and `final` as `constant`
- [x] DA04 Global / module-level variable: other top-level variables as `variable`
- [x] DA05 Local variable: `var`, `final`, typed declarations (several per line), `for` and `for-in` variables are `variable`s of their callable (`tests/local_variables.rs`)
- [x] DA06 Parameter: positional, optional `[…]`, named `{…}` and `this.x` parameters are `variable`s of their callable; type, kind and default are in its details (`tests/details.rs`)
**Relations**

- [x] RE01 Calls: `f(x)`, `f<T>(x)`, `a.f(x)`, `a?.f()` and cascade sections `a..f()` call `f`; `T.f()` calls `f` of `T`; the initializer of a top-level variable is that variable's (`tests/names.rs`)
- [x] RE02 Constructor call: `new T()`, `const T()`, `T()` and `T<A>()` call `T`; `T.name()`, `: this.name()`, a redirecting factory and an enum entry `a.name()` call `name` of `T` (`tests/names.rs`)
- [x] RE03 Super / base constructor call: `: super(…)` initializers give `calls super`; `super.m()` calls `m` (`tests/nested_functions.rs`)
- [x] RE04 Imports: `import`, `export` and `part` give `imports` of the module: a relative URI resolves to its file, `package:p/a/b.dart` names `b` under `a`, `dart:x` is external (`tests/depgraph.rs`)
- [x] RE05 Class extends class: `extends` gives `extends`
- [x] RE06 Implements interface / trait: `with` and `implements` give `implements`
- [x] RE07 Interface extends interface / supertrait: a mixin's `on` clause gives `extends`
- [x] RE08 Decorator / annotation / attribute: an annotation gives `references` to its constant or class, `@override` excepted (`tests/names.rs`)
- [ ] RE10 Cross-language HTTP link: no HTTP route detection
**Search and lookup**

- [x] SE01 Find a definition: `find_symbol` finds classes and methods across files, with their parent (`tests/index_integration.rs`)
- [x] SE02 Callers and callees: `find_calls` and `find_callers` across files, `super` calls included (`tests/index_integration.rs`, `tests/inheritance.rs`)
- [x] SE03 Every use: `find_references` lists `extends`, `implements`, `imports`, calls, written types, tear-offs, and constants or members read as `name`, `T.name` or `this.name`; `x.name` of an unknown type is not listed (`tests/names.rs`, `tests/inheritance.rs`, `tests/index_integration.rs`)
- [x] SE04 Blast radius and context: `impact_analysis(Cart)` reaches its caller `emptyCart` (`omni_tools.rs`)
- [x] SE05 Exact text in strings: single, double and triple-quoted string text is collected, cut at each `$x` or `${…}`; raw strings are skipped (`tests/literals.rs`)
**Code quality**

- [x] QU01 Dead code: unused top-level functions and classes are reported, used ones are not (`tests/unused.rs`)
- [x] QU02 Repeated code: `DartTokenSource`: the same method body in two files is one group, different bodies none (`tests/duplicates.rs`)
**Structure**

- [x] ST01 Import graph: relative imports resolve to the imported file across directories (`tests/depgraph.rs`)
- [x] ST02 File outline: Dart bodies are braces, so the skeleton collapses them (`omni_tools.rs`)
- [ ] ST03 Declared dependencies: `pubspec.yaml` is not read

**Not applicable:**

- — FN06 Destructor / finalizer: Dart has no destructors
- — FN10 Overloads kept apart: Dart has no overloads
- — TY03 Struct: Dart has no struct
- — TY04 Union: Dart has no unions
- — TY05 Interface / protocol: every Dart class is an interface; `interface class` is a `class` (TY01)
- — TY06 Interface members: Dart has no separate interface declaration
- — TY11 Nested / inner class: Dart has no nested classes
- — TY12 Anonymous class: Dart has no anonymous classes
- — TY13 Partial class: Dart has no partial classes
- — TY14 Singleton / companion object: Dart has no singleton or companion declaration
- — DA07 Macro / preprocessor define: Dart has no macros or preprocessor
- — RE09 Struct / type embedding: Dart has no struct embedding

Markup features (MK) do not apply to code languages.

## Solidity (`solidity`)

Done 34 · Partial 3 · Not done 2 · Not verified 0 · Not applicable 16

**Functions and methods**

- [x] FN01 Top-level function: free `function` at file scope
- [x] FN04 Method: functions and modifiers of a contract, interface or library are `method`s
- [x] FN05 Constructor: `constructor` is a `method` named `constructor`; `receive` and `fallback` likewise
- [x] FN08 Abstract / pure virtual method: an interface function without a body is a `method`
- [x] FN10 Overloads kept apart: overloads are separate rows with the same name and parent
**Types and object-oriented programming**

- [x] TY01 Class: `contract`
- [x] TY02 Abstract class: `abstract contract` is a `class`
- [x] TY03 Struct: `struct`, with its members as `field`s
- [x] TY05 Interface / protocol: `interface` as `interface`
- [x] TY06 Interface members: interface functions are `method`s of the interface
- [x] TY07 Trait / mixin: `library` as `class`, with its functions as members (`tests/uses.rs`)
- [x] TY08 Enum: `enum`
- [x] TY09 Enum members: enum values as `constant` of the enum
- [x] TY11 Nested / inner class: a struct or enum declared in a contract has the contract as parent
- [x] TY15 Type alias: `type T is uint256` as `type_alias`
- [x] TY16 Module / namespace / package: file `module` row
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: state variables as `field` of the contract
- [x] DA03 Constant (module or global): `constant` and `immutable` state variables and file-level `constant`s as `constant`
- [x] DA05 Local variable: declarations, each named slot of a tuple declaration, `for` variables, named return values, the variables of `try … returns (…)` and `catch (…)` and what an `assembly` block binds are `variable`s of their callable (`tests/local_variables.rs`, `tests/uses.rs`)
- [x] DA06 Parameter: parameters of functions, modifiers, constructors and `fallback`/`receive` are `variable`s of them; type and data location are in the details, with the `returns (…)` type (`tests/details.rs`)
**Relations**

- [x] RE01 Calls: `f(x)`, `a.f(x)`, `a.f{value: v}(x)` and header modifiers call their name (`tests/uses.rs`)
- [x] RE02 Constructor call: `new T(…)` and `new T{value: v}(…)` call `T`; `new T[](n)` calls nothing (`tests/uses.rs`)
- [x] RE03 Super / base constructor call: a base constructor run from a constructor header (`Base(o)`) or an `is Base(x)` list calls `Base`; `super.f()` calls `f` (`tests/inheritance.rs`)
- [x] RE04 Imports: `import` gives `imports` of the file, and `references` to each name of `import {A as B}`, where `B` means `A` (`tests/uses.rs`)
- [x] RE05 Class extends class: `contract A is B` gives `extends B`
- [~] RE06 Implements interface / trait: `is` gives `extends` for every ancestor; the grammar does not tell an interface from a contract, so there is no `implements`
- [x] RE07 Interface extends interface / supertrait: `interface I is J` gives `extends J`
- [~] RE08 Decorator / annotation / attribute: `override(A)` and `using L for T` give `references`; a bare `override` and `virtual` are not recorded (`tests/uses.rs`)
- [ ] RE10 Cross-language HTTP link: no HTTP route detection
**Search and lookup**

- [x] SE01 Find a definition: `find_symbol` finds contracts and functions across files, with their parent (`tests/index_integration.rs`)
- [x] SE02 Callers and callees: `find_calls` and `find_callers` across files, base constructors included (`tests/index_integration.rs`, `tests/inheritance.rs`)
- [~] SE03 Every use: `find_references` lists `extends`, `imports` and uses of types, state variables, constants, enum values and functions as values (`tests/inheritance.rs`, `tests/uses.rs`); a struct field read through a variable is not recorded
- [x] SE04 Blast radius and context: `impact_analysis(_pay)` reaches its caller `release` (`omni_tools.rs`)
- [x] SE05 Exact text in strings: `"…"`, `'…'` and `unicode"…"` text is collected; import paths are skipped (`tests/literals.rs`)
**Code quality**

- [x] QU01 Dead code: unused free functions and contracts are reported, used ones are not; a deployed contract with no caller in the repository is reported too (`tests/unused.rs`)
- [x] QU02 Repeated code: `SolidityTokenSource`: the same function body in two files is one group, different bodies none (`tests/duplicates.rs`)
**Structure**

- [x] ST01 Import graph: relative imports resolve to the imported file across directories; a package path keeps its directory (`tests/depgraph.rs`)
- [x] ST02 File outline: Solidity bodies are braces, so the skeleton collapses them (`omni_tools.rs`)
- [ ] ST03 Declared dependencies: no manifest the index reads (`foundry.toml`, `hardhat.config`)

**Not applicable:**

- — FN02 Nested function: Solidity has no nested functions
- — FN03 Lambda or closure assigned to a name: Solidity has no closures
- — FN06 Destructor / finalizer: Solidity has no destructors
- — FN07 Operator overload: Solidity has no operator overloading except `using for` operator bindings
- — FN09 Property accessors (get/set): Solidity has no accessor pairs; a `public` state variable is a field
- — FN11 Function assigned to a member: Solidity has no closures
- — FN12 Test declared by a call: tests are functions
- — TY04 Union: Solidity has no unions
- — TY10 Record / data class: Solidity has no record or data class
- — TY12 Anonymous class: Solidity has no anonymous contract
- — TY13 Partial class: Solidity has no partial contract
- — TY14 Singleton / companion object: Solidity has no singleton declaration
- — DA02 Constructor-promoted field: Solidity has no constructor-promoted fields
- — DA04 Global / module-level variable: Solidity has no module-level mutable variables
- — DA07 Macro / preprocessor define: Solidity has no macros
- — RE09 Struct / type embedding: Solidity has no struct embedding

Markup features (MK) do not apply to code languages.

## R (`r`)

Done 25 · Partial 3 · Not done 6 · Not verified 0 · Not applicable 21

**Functions and methods**

- [x] FN01 Top-level function: `name <- function(…)` at file scope is a `function`
- [x] FN02 Nested function: a function bound inside a function is a `function` with that function as parent; its calls are its own (`tests/nested_functions.rs`)
- [x] FN03 Lambda or closure assigned to a name: `name <- function(…)` and `name <- \(x) …` are `function`s wherever bound, of the function around them inside one; an anonymous function passed as an argument keeps its calls with that function (`tests/nested_functions.rs`)
- [x] FN04 Method: `methods = list(…)` of a reference class, R6 members, `setMethod`, `setReplaceMethod` and S7 `method(g, A) <-` give `method`s of their class; methods added later with `A$methods(…)` or `A$set(…)` are not recorded (`tests/scope_and_objects.rs`)
- [~] FN05 Constructor: `initialize` and R6 `initialize` are methods named `initialize`; S4 `new()` has no definition
- [x] FN07 Operator overload: infix operators defined as ``%+%`` <- function… are `function`s named without backticks
- [~] FN09 Property accessors (get/set): R6 `active` bindings are methods; there are no getter and setter pairs
- [ ] FN11 Function assigned to a member: `o$f <- function() …` gives no symbol for the function; its calls belong to the function or file around it
- [ ] FN12 Test declared by a call: `test_that("adds", { … })` declares no test; its calls belong to the function or file around it
**Types and object-oriented programming**

- [x] TY01 Class: `setClass`, `setRefClass`, `R6Class` and S7 `new_class` are `class`es
- [~] TY07 Trait / mixin: an S4 class union (`setClassUnion`) is a `class` that the members declared before it in the file extend; other members are not linked
- [x] TY16 Module / namespace / package: file `module` row
**Fields, constants and variables**

- [x] DA01 Field / instance attribute: S4 slots, reference-class `fields` and R6 non-function members are `field`s
- [x] DA04 Global / module-level variable: file-scope bindings that are not functions or classes are `variable`s
- [x] DA05 Local variable: `<-`, `=` and `->` bindings and `for` variables are `variable`s of their function; `<<-` binds in an enclosing scope and is not a local (`tests/local_variables.rs`)
- [x] DA06 Parameter: parameters of functions and methods are `variable`s of them; defaults and `...` (variadic) are in the details (`tests/details.rs`)
**Relations**

- [x] RE01 Calls: `f(x)`, `pkg::f(x)`, `obj$f(x)` and pipe stages call `f`, and `f(x) <- v` calls `f<-`; default values count (`tests/scope_and_objects.rs`)
- [x] RE02 Constructor call: `Cls$new(…)`, `pkg::Cls$new(…)` and `new("Cls", …)` call `Cls` (`tests/nested_functions.rs`, `tests/inheritance.rs`)
- [x] RE03 Super / base constructor call: `callSuper(…)`, `callNextMethod(…)` and `NextMethod(…)` call `super`; `super$f()` calls `f` (`tests/inheritance.rs`)
- [x] RE04 Imports: `library`, `require`, `requireNamespace`, `loadNamespace` and `source` give `imports`
- [x] RE05 Class extends class: `contains`, R6 `inherit`, S7 `parent` and unnamed `representation` entries give `extends`
- [ ] RE06 Implements interface / trait: R has no interface declaration; for `setClassUnion` see TY07
- [ ] RE08 Decorator / annotation / attribute: R has no decorators; roxygen tags in comments are not read
- [ ] RE10 Cross-language HTTP link: no HTTP route detection
**Search and lookup**

- [x] SE01 Find a definition: `find_symbol` finds classes and methods across files, with their parent (`tests/index_integration.rs`)
- [x] SE02 Callers and callees: `find_calls` and `find_callers` across files, `super` and constructor calls included (`tests/index_integration.rs`, `tests/inheritance.rs`)
- [x] SE03 Every use: `find_references` lists `extends` and `imports` across files, and functions used as values (`tests/inheritance.rs`, `tests/index_integration.rs`)
- [x] SE04 Blast radius and context: `impact_analysis(fit_trend)` reaches its caller `report_trend` (`omni_tools.rs`)
- [x] SE05 Exact text in strings: `"…"`, `'…'` and raw `r"(…)"` text is collected; names given to `library` or `source` are skipped (`tests/literals.rs`)
**Code quality**

- [x] QU01 Dead code: unused functions and classes are reported, used ones are not (`tests/unused.rs`)
- [x] QU02 Repeated code: `RTokenSource`: the same function body in two files is one group, different bodies none (`tests/duplicates.rs`)
**Structure**

- [x] ST01 Import graph: `source("R/f.R")` resolves to that file from the project root; `library(x)` is an external package (`tests/depgraph.rs`)
- [x] ST02 File outline: R function bodies are braces, so the skeleton collapses them (`omni_tools.rs`)
- [ ] ST03 Declared dependencies: `DESCRIPTION` and `renv.lock` are not read

**Not applicable:**

- — FN06 Destructor / finalizer: R has no destructors; R6 `finalize` is an ordinary method
- — FN08 Abstract / pure virtual method: R has no abstract methods
- — FN10 Overloads kept apart: R has no overloads; `setMethod` signatures give separate rows with different parents
- — TY02 Abstract class: R has no abstract class declaration
- — TY03 Struct: R has no struct
- — TY04 Union: R has no unions
- — TY05 Interface / protocol: R has no interface declaration
- — TY06 Interface members: R has no interface members
- — TY08 Enum: R has no enum declaration
- — TY09 Enum members: R has no enum declaration
- — TY10 Record / data class: R has no record declaration; S4 classes are TY01
- — TY11 Nested / inner class: R has no nested class declaration
- — TY12 Anonymous class: R has no anonymous class declaration
- — TY13 Partial class: R has no partial classes
- — TY14 Singleton / companion object: R has no singleton declaration
- — TY15 Type alias: R has no type aliases
- — DA02 Constructor-promoted field: R has no constructor-promoted fields
- — DA03 Constant (module or global): R has no constants
- — DA07 Macro / preprocessor define: R has no macros
- — RE07 Interface extends interface / supertrait: R has no interface inheritance
- — RE09 Struct / type embedding: R has no struct embedding

Markup features (MK) do not apply to code languages.

## HTML (`html`)

Done 5 · Partial 1 · Not done 6 · Not verified 0 · Not applicable 4

- [x] MK01 Find a definition: by `id`
- [x] MK02 Find references: `#id`, and `.class` of any element
- [ ] MK03 Dead code: markup-only fixture returns no candidates
- [ ] MK04 Repeated code: markup-only duplicate report returns no candidates
- [x] MK05 Import graph: `<link>` and `<script src>` edges, no external
- [x] MK06 File outline: `get_file_skeleton` returned the HTML outline
- [x] MK07 Exact text in strings: Exact-phrase search finds element text and reader-facing attributes.

Constructs:

- [x] element with an `id`
- [~] element with only a `class`: its classes are references of the nearest element with an `id`, or of the file; it is not a symbol
- [ ] inline `<style>` content
- [x] event attributes such as `onclick`: each function the handler calls by name is a `calls` relation to a JavaScript function
- [~] template syntax such as `{% %}`: the file is indexed and class names leave the tags out; an `id` or link built by a tag keeps it as text
- [~] inline `<script>` content: calls of other files' functions and module imports; its declarations are not symbols
- [~] `<form action method>`: a use of that HTTP endpoint (RE10); `<a href>` and `fetch` in `<script>` are not read

**Not applicable:**

- none

**Code features (not applicable to markup):**

- — Functions and methods: HTML has no code constructs (FN01 Top-level function; FN02 Nested function; FN03 Lambda or closure assigned to a name; FN04 Method; FN05 Constructor; FN06 Destructor / finalizer; FN07 Operator overload; FN08 Abstract / pure virtual method; FN09 Property accessors (get/set); FN10 Overloads kept apart)
- — Types and object-oriented programming: HTML has no code constructs (TY01 Class; TY02 Abstract class; TY03 Struct; TY04 Union; TY05 Interface / protocol; TY06 Interface members; TY07 Trait / mixin; TY08 Enum; TY09 Enum members; TY10 Record / data class; TY11 Nested / inner class; TY12 Anonymous class; TY13 Partial class; TY14 Singleton / companion object; TY15 Type alias; TY16 Module / namespace / package)
- — Fields, constants and variables: HTML has no code constructs (DA01 Field / instance attribute; DA02 Constructor-promoted field; DA03 Constant (module or global); DA04 Global / module-level variable; DA05 Local variable; DA06 Parameter; DA07 Macro / preprocessor define)
- — Relations: HTML has no code constructs (RE01 Calls; RE02 Constructor call; RE03 Super / base constructor call; RE04 Imports; RE05 Class extends class; RE06 Implements interface / trait; RE07 Interface extends interface / supertrait; RE08 Decorator / annotation / attribute; RE09 Struct / type embedding)

Search, quality and structure features that apply to markup are the MK features above.

### CSS (`css`)

Done 7 · Partial 1 · Not done 6 · Not verified 0 · Not applicable 4

- [x] MK01 Find a definition: by selector
- [x] MK02 Find references: HTML class and ID selectors resolve to their CSS elements (HTML integration tests)
- [ ] MK03 Dead code: markup-only fixture returns no candidates
- [ ] MK04 Repeated code: markup-only duplicate report returns no candidates
- [x] MK05 Import graph: local `@import` edge, no external
- [x] MK06 File outline: `get_file_skeleton` returned the CSS outline
- [x] MK07 Exact text in strings: Exact-phrase search finds generated text in `content` strings.

Constructs:

- [x] rule for each full selector and atom
- [x] nested rules: corpus resolves nested selectors and preserves their ranges
- [x] rules inside `@media`
- [ ] declarations and values: CSS indexing emits selectors, not declaration/value symbols
- [x] custom properties (`--p_brand`): each declaration is a `variable`, and `var(--p_brand)` references it
- [x] `@keyframes`: an `animation` symbol, referenced by each name in `animation` / `animation-name`
- [ ] pseudo-classes as atoms

**Not applicable:**

- none

**Code features (not applicable to markup):**

- — Functions and methods: CSS has no code constructs (FN01 Top-level function; FN02 Nested function; FN03 Lambda or closure assigned to a name; FN04 Method; FN05 Constructor; FN06 Destructor / finalizer; FN07 Operator overload; FN08 Abstract / pure virtual method; FN09 Property accessors (get/set); FN10 Overloads kept apart)
- — Types and object-oriented programming: CSS has no code constructs (TY01 Class; TY02 Abstract class; TY03 Struct; TY04 Union; TY05 Interface / protocol; TY06 Interface members; TY07 Trait / mixin; TY08 Enum; TY09 Enum members; TY10 Record / data class; TY11 Nested / inner class; TY12 Anonymous class; TY13 Partial class; TY14 Singleton / companion object; TY15 Type alias; TY16 Module / namespace / package)
- — Fields, constants and variables: CSS has no code constructs (DA01 Field / instance attribute; DA02 Constructor-promoted field; DA03 Constant (module or global); DA04 Global / module-level variable; DA05 Local variable; DA06 Parameter; DA07 Macro / preprocessor define)
- — Relations: CSS has no code constructs (RE01 Calls; RE02 Constructor call; RE03 Super / base constructor call; RE04 Imports; RE05 Class extends class; RE06 Implements interface / trait; RE07 Interface extends interface / supertrait; RE08 Decorator / annotation / attribute; RE09 Struct / type embedding; RE10 Cross-language HTTP link)

Search, quality and structure features that apply to markup are the MK features above.

### XML (`xml`)

Done 4 · Partial 0 · Not done 7 · Not verified 0 · Not applicable 4

- [x] MK01 Find a definition: by `id`, `name` or `Name`
- [ ] MK02 Find references: XML emits no relations (confirmed by corpus and parse tests)
- [ ] MK03 Dead code: markup-only fixture returns no candidates
- [ ] MK04 Repeated code: markup-only duplicate report returns no candidates
- [ ] MK05 Import graph: XML emits no imports or other relations (confirmed by tests)
- [x] MK06 File outline: `get_file_skeleton` returned the XML outline
- [x] MK07 Exact text in strings: Exact-phrase search finds element text and CDATA.

Constructs:

- [x] element with `id` or `name`
- [ ] unnamed elements
- [ ] attributes
- [ ] text

**Not applicable:**

- none

**Code features (not applicable to markup):**

- — Functions and methods: XML has no code constructs (FN01 Top-level function; FN02 Nested function; FN03 Lambda or closure assigned to a name; FN04 Method; FN05 Constructor; FN06 Destructor / finalizer; FN07 Operator overload; FN08 Abstract / pure virtual method; FN09 Property accessors (get/set); FN10 Overloads kept apart)
- — Types and object-oriented programming: XML has no code constructs (TY01 Class; TY02 Abstract class; TY03 Struct; TY04 Union; TY05 Interface / protocol; TY06 Interface members; TY07 Trait / mixin; TY08 Enum; TY09 Enum members; TY10 Record / data class; TY11 Nested / inner class; TY12 Anonymous class; TY13 Partial class; TY14 Singleton / companion object; TY15 Type alias; TY16 Module / namespace / package)
- — Fields, constants and variables: XML has no code constructs (DA01 Field / instance attribute; DA02 Constructor-promoted field; DA03 Constant (module or global); DA04 Global / module-level variable; DA05 Local variable; DA06 Parameter; DA07 Macro / preprocessor define)
- — Relations: XML has no code constructs (RE01 Calls; RE02 Constructor call; RE03 Super / base constructor call; RE04 Imports; RE05 Class extends class; RE06 Implements interface / trait; RE07 Interface extends interface / supertrait; RE08 Decorator / annotation / attribute; RE09 Struct / type embedding; RE10 Cross-language HTTP link)

Search, quality and structure features that apply to markup are the MK features above.

### XAML (`xaml`)

Done 7 · Partial 1 · Not done 5 · Not verified 0 · Not applicable 4

- [x] MK01 Find a definition: by `x:Name`
- [x] MK02 Find references: event handler names
- [ ] MK03 Dead code: markup-only fixture returns no candidates
- [ ] MK04 Repeated code: markup-only duplicate report returns no candidates
- [~] MK05 Import graph: relative source resolves; absolute `pack:` source emits no import relation
- [x] MK06 File outline: `get_file_skeleton` returned the XAML outline
- [x] MK07 Exact text in strings: Exact-phrase search finds element text and UI text attributes.

Constructs:

- [x] `x:Name`
- [x] event handler `Click` → code-behind name (unresolved here)
- [x] relative `ResourceDictionary Source`
- [ ] `{Binding …}` values
- [ ] absolute `pack:` resource URI produces no import relation (MCT probe)
- [ ] other attributes

**Not applicable:**

- none

**Code features (not applicable to markup):**

- — Functions and methods: XAML has no code constructs (FN01 Top-level function; FN02 Nested function; FN03 Lambda or closure assigned to a name; FN04 Method; FN05 Constructor; FN06 Destructor / finalizer; FN07 Operator overload; FN08 Abstract / pure virtual method; FN09 Property accessors (get/set); FN10 Overloads kept apart)
- — Types and object-oriented programming: XAML has no code constructs (TY01 Class; TY02 Abstract class; TY03 Struct; TY04 Union; TY05 Interface / protocol; TY06 Interface members; TY07 Trait / mixin; TY08 Enum; TY09 Enum members; TY10 Record / data class; TY11 Nested / inner class; TY12 Anonymous class; TY13 Partial class; TY14 Singleton / companion object; TY15 Type alias; TY16 Module / namespace / package)
- — Fields, constants and variables: XAML has no code constructs (DA01 Field / instance attribute; DA02 Constructor-promoted field; DA03 Constant (module or global); DA04 Global / module-level variable; DA05 Local variable; DA06 Parameter; DA07 Macro / preprocessor define)
- — Relations: XAML has no code constructs (RE01 Calls; RE02 Constructor call; RE03 Super / base constructor call; RE04 Imports; RE05 Class extends class; RE06 Implements interface / trait; RE07 Interface extends interface / supertrait; RE08 Decorator / annotation / attribute; RE09 Struct / type embedding; RE10 Cross-language HTTP link)

Search, quality and structure features that apply to markup are the MK features above.

### Markdown (`markdown`)

Done 9 · Partial 1 · Not done 4 · Not verified 0 · Not applicable 4

- [x] MK01 Find a definition: notes and headings
- [x] MK02 Find references: wiki links and anchors
- [ ] MK03 Dead code: markup-only fixture returns no candidates
- [ ] MK04 Repeated code: markup-only duplicate report returns no candidates
- [~] MK05 Import graph: only `![[embeds]]` are edges
- [x] MK06 File outline: `get_file_skeleton` returned the Markdown heading outline
- [ ] MK07 Exact text in strings: exact-phrase search found no Markdown paragraph text

Constructs:

- [x] note module and headings with `level`
- [x] `[[WikiLink]]` references
- [x] `#anchor` links resolve note and heading relations (MCT integration tests)
- [ ] inline `#tags` not found by name
- [x] frontmatter tags, aliases and title are queryable (Markdown corpus tests)
- [x] `![[embed]]` imports
- [x] code spans and tables: links/tags in code are ignored and table links/tags are scanned (corpus tests)

**Not applicable:**

- none

**Code features (not applicable to markup):**

- — Functions and methods: Markdown has no code constructs (FN01 Top-level function; FN02 Nested function; FN03 Lambda or closure assigned to a name; FN04 Method; FN05 Constructor; FN06 Destructor / finalizer; FN07 Operator overload; FN08 Abstract / pure virtual method; FN09 Property accessors (get/set); FN10 Overloads kept apart)
- — Types and object-oriented programming: Markdown has no code constructs (TY01 Class; TY02 Abstract class; TY03 Struct; TY04 Union; TY05 Interface / protocol; TY06 Interface members; TY07 Trait / mixin; TY08 Enum; TY09 Enum members; TY10 Record / data class; TY11 Nested / inner class; TY12 Anonymous class; TY13 Partial class; TY14 Singleton / companion object; TY15 Type alias; TY16 Module / namespace / package)
- — Fields, constants and variables: Markdown has no code constructs (DA01 Field / instance attribute; DA02 Constructor-promoted field; DA03 Constant (module or global); DA04 Global / module-level variable; DA05 Local variable; DA06 Parameter; DA07 Macro / preprocessor define)
- — Relations: Markdown has no code constructs (RE01 Calls; RE02 Constructor call; RE03 Super / base constructor call; RE04 Imports; RE05 Class extends class; RE06 Implements interface / trait; RE07 Interface extends interface / supertrait; RE08 Decorator / annotation / attribute; RE09 Struct / type embedding; RE10 Cross-language HTTP link)

Search, quality and structure features that apply to markup are the MK features above.
