# Phases 2 and 3: requested changes and progress

One file for everything requested in the "Plan de ejecución intensiva"
(2026-11-09) and the authorization message that followed it (2026-11-10), and
how far each item has got. Update a box only once its tests have passed. Every
number below was measured; none is an estimate.

Legend: `[x]` done (PR open or merged), `[~]` partly done, `[ ]` not started,
`[!]` blocked until the maintainer decides.

## Rules in force

From `rules.md` and the two messages:

- TDD for every defect fix and parser change. Small, coherent commits and PRs.
- `scripts/unix/check.sh` green before every commit.
- Open an issue before changing `LanguageParser`, the SQLite schema or MCP
  signatures. Repository content is in English.
- Constraints quoted verbatim:
  - "No marcar un símbolo como `external` únicamente por su nombre o porque no se encuentre un candidato."
  - "No modifiques una prueba únicamente para adaptar el resultado esperado a un comportamiento incorrecto"
  - "No modificar las referencias de benchmarks para ocultar regresiones"
  - "No descartes ni sobrescribas cambios existentes."
  - "No inventes resultados ni porcentajes de mejora."
  - "No presentes una estimación de rendimiento como resultado medido."
  - "No implementes una prohibición global de relaciones entre producción y fixtures: resuelve las relaciones utilizando evidencia real del código."
  - "No conviertas una relación ambigua en confirmada sin evidencia."
  - "No hagas merges automáticos."
  - "Solo detente cuando exista un bloqueo real, un fallo de seguridad o una decisión arquitectónica fuera del alcance autorizado."
- A report contains only: completed blocks, issue and PR links, test
  results, metrics, blockers and remaining work.

## Issues

- #320: resolution precision (D2–D6, evidence on `RelationHit`).
- #321: enriched symbol model (ADR-034).
- #322: reference counts (D7).
- #330: store each relation's resolution at index time. Blocked, see below.

## Block 0: close the current PR

- [x] `feat/rust-parser-next` published and merged (#318).

## Block 1: defects D2–D9

- [x] **D2, false targets in fixtures and builtins.** Python `open`/`len` and
      TS `Math.max` fixed through builtin and import evidence, with no
      production → fixture ban: #319, #323.
- [~] **D3, non-callable targets.** Java is done: a call never resolves to a
      field (#319). Not done for C# and Kotlin, where a delegate field or a
      function-typed property can be called.
  - [!] #365: the fix needs a predicate in the `relation_candidates` view
        (a migration). On this repository all 27 C#/Kotlin calls with a
        `Field` candidate are ambiguous, and every such field is
        non-callable (`new Price(…)` next to `Price Price { get; }`).
        Waiting for the maintainer.
- [x] **D4, variable scopes.** A function's variable or a Lua file-level
      `local` is a candidate only in its own file (migration 15): #324.
- [~] **D5, receiver types.** Java (#319), JS/TS #326, Kotlin #327, C#
      #328, Go #329.
  - [x] Rust, proven receivers only: a local whose only binding in the
        function states its type (a parameter `x: T`/`&T`/`&mut T`/`T<..>`,
        `let x: T`, `let x = T { .. }`) qualifies `x.m()` by `T`, as a
        method; a type the file imports from another crate also carries
        that crate as module evidence (`use serde_json::Value`). A type
        parameter, a `dyn`/`impl` type, a std type (`String`,
        `Box<T>`), an aliased import, or a name imported from two crates
        is not proof; `self.m()` is unchanged. This repository: 199 ambiguous
        calls became resolved, each to the stated type (112 in the same
        file, 87 through a `use`); 144 resolved calls became unresolved,
        all wrong before (`tree_sitter::Node` `walk()`/`parent()` →
        `Search.walk`/`Ctx.parent`); 43 ambiguous calls became unresolved
        (std containers behind a `type` alias, `serde_json::Value`,
        `tracing` types). No right resolution was lost; dead code
        unchanged.
  - [x] Python, proven receivers only: `self.m()`/`cls.m()` when the class
        body defines `m`, a parameter annotated with a class, a local bound
        once to `T(…)` or `x: T = …`, and `T.m()` on a class the file
        defines or imports are qualified by that class; a receiver typed by
        a builtin container or `str` (`opts: dict`, `rows = []`) is
        external. Any other receiver is left to name resolution, which
        keeps the `[!]` question below open for Python too. This
        repository: 30 ambiguous calls became resolved, each to the stated
        class; 20 resolved calls became external, all wrong before
        (`list.extend` → `Report.extend`, `dict.values` →
        `Repository.values`); `Path.home()` lost a wrong target; 644
        unresolved or ambiguous builtin calls became external. No right
        resolution was lost; dead code unchanged.
  - [x] Python `self.attr.m()`: qualified by the type the enclosing class
        annotates for `attr` (`attr: T` in its body, `self.attr: T = …` in
        a method), external for a builtin type, when the class defines no
        method or class `attr`, every type the file states for an attribute
        `attr` (annotations, `x.attr = U(…)`, literals) agrees, and the file
        sets no attribute dynamically (`setattr`, `__dict__`, `vars`,
        `__setattr__`, `__getattr__`). This repository: 3 unresolved calls
        became external (`str.casefold`/`str.strip` on `str` attributes of
        the Python corpus); no qualifier or other language changed; dead
        code unchanged (124).
  - [x] Kotlin, literal receivers: `"x".trim()`, `5.toString()` and
        `'c'.code` are qualified by `String`, `Int` or `Char`, so a
        same-named method of a repository class is no candidate. Only plain
        decimal digits that fit an `Int` count (no `L` suffix, radix prefix
        or larger value), and an extension function the repository declares
        on that type still resolves (`fun String.shout()`). On a scratch
        project, `"x".trim()` next to `Util.trim` went from ambiguous to
        without candidates. Test: `mct-lang-kotlin/tests/literal_receivers.rs`;
        the corpus snapshot is unchanged.
  - [x] PHP, proven receivers only: `$x->m()` is qualified by the class a
        parameter is typed with (`A $x`, `?A $x`, resolved through `use`
        aliases and the namespace) when the body never assigns `$x`, by the
        class of a local assigned exactly once `new A(…)`, and by
        `(new A())->m()`. A union or builtin type, an untyped parameter, a
        second assignment, `foreach`, `global`, `static`, `catch`, a
        by-reference use and any closure scope prove nothing, so the call
        stays a member call. On a scratch project with two classes that both
        declare `m`, 3 ambiguous calls (2 candidates) became resolved (1).
        Test: `mct-lang-php/tests/receivers.rs`; the Laravel fixture's
        `Payer $payer` (an alias of `Customer`) now resolves, and its test
        was updated on purpose.
  - [x] C++, declared receivers only: `x.m()` and `p->m()` on a variable the
        enclosing function declares with one class (a parameter, a local, a
        pointer or reference, `const` or not) are qualified by that class as
        a method; a `std::` type is external. `auto`, a builtin or a
        qualified project type, a template parameter and a name declared
        with two types in the function (a shadowing block, a lambda
        parameter) prove nothing, so the call is left as it was. A type
        alias is not followed: a receiver declared with an alias name gets
        no candidate. On a scratch project with two classes that both
        declare `m`, 4 ambiguous calls (2 candidates) became resolved (1).
        Test: `mct-lang-cpp/tests/receivers.rs`; the corpus snapshot is
        unchanged.
  - [!] Whether Kotlin (#327) and C# (#328) adopt Go's rule for a receiver
        with no stated type. Today that loses 12 (Kotlin) and 25 (C#) right
        resolutions. Waiting for the maintainer.
- [~] **D6, imports and aliases.** The imported module is carried as call
      evidence for Python and JS/TS (#323). Aliases, globs, Rust inline
      modules and name collisions across the other languages are not
      checked yet.
  - [x] Rust: a bare name a `use` of another crate brings in gets the crate
        as module evidence, in calls, type references, derive and
        attribute arguments, path qualifiers and trait names. It carries
        none for a `crate::`/`self::`/`super::` path, an alias, a declared
        or locally bound name, a path from a module of the file, or a file
        that may import its own package (tests, examples, benches,
        binaries, build scripts). On this repository, Rust relations went
        441 ambiguous → resolved, 144 ambiguous → unresolved, and
        90 resolved → unresolved. Every one of the 90 was wrong:
        `rusqlite::Connection` → `web/http.rs`, `serde::Serialize` → a
        `depgraph` fixture, `tree_sitter::Tree` → `Action.Tree`. One
        `reindex` call in a test went resolved → ambiguous. Dead code is
        unchanged (124). Test: `mct-lang-rust/tests/import_evidence.rs`.
        A package whose directory has another name loses the edge: #374.
        Fixed by ADR-043 (migration 26): `cargo_packages` maps each
        `[lib]`/`[package]` name to its directory, and a module equal to it
        matches symbols under that directory, not under a nested package.
        Tests: `relation_resolution.rs` (`cargo_library_*`). Repository
        snapshot: 44 packages, no relation changes state.
  - [x] Lua: a call through a module a literal `require` bound
        (`a.render(1)` after `local a = require("a")`, a dotted path
        `require("lib.c")`, or `render(3)` after
        `local render = require("b").render`) is declared in that module's
        file. A table the file builds itself, a rebound `require` and a
        field alias renamed away from the field prove nothing. This
        repository's Lua (368 calls): 8 ambiguous calls changed. 6 went to
        one candidate (`ratelimit.new` 7 → 1, `inventory.log` 2 → 1, among
        others), and 2 `http.new()` calls on `require("resty.http")`, a
        third-party module, went from 7 wrong candidates to none. Test:
        `mct-lang-lua/tests/require_calls.rs`; the corpus snapshot is
        unchanged.
  - [x] PHP: `use function B\render as draw;` makes `draw(2)` a call to
        `render` with the namespace `B`, so it reaches that function and
        never another namespace's `render`. Before, the call was recorded
        under the alias and matched nothing. An unqualified name no import
        binds keeps its resolution. On a scratch project with two
        namespaced `render`, the aliased call went from unresolved to
        resolved (1). Test: `mct-lang-php/tests/function_aliases.rs`; the
        corpus snapshot is unchanged.
  - [x] Kotlin: a bare call of a function the file imports
        (`import a.render`, or `import b.render as draw` and `draw(1)`)
        carries the package segment as module evidence, so it reaches the
        `render` under `a/` and not another package's. An aliased call is
        recorded under the function's own name. A name the file declares, a
        wildcard import, a type import (uppercase last segment) and a name
        two imports bind prove nothing. On a scratch project with two
        packages that both declare `render`, 2 calls became resolved (1
        candidate) from ambiguous (2) and unresolved (the alias). Test:
        `mct-lang-kotlin/tests/function_imports.rs`; the corpus snapshot is
        unchanged.
  - [x] Java: a bare call of a member the file imports statically one by
        one (`import static a.Fmt.render;`) is that type's method under
        that package, and a JDK one (`java.lang.Math.max`) is external. A
        wildcard static import, a name two static imports bind, a method of
        the name the file declares, and a class that names a superclass or
        interfaces (or an anonymous class body) prove nothing, because an
        inherited method hides the import (JLS 6.4.1). On a scratch project
        with two `Fmt.render`, 1 ambiguous call (2 candidates) became
        resolved (1). One test changed on purpose:
        `jdk_imports.rs` pinned `requireNonNull` under
        `import static java.util.Objects.requireNonNull` as not external,
        which was the gap. Test: `mct-lang-java/tests/static_imports.rs`;
  - [x] C#: a bare call in a file with exactly one `using static NS.Type;`
        is that type's method under that namespace, or the framework's
        (external) for `System`/`Microsoft`. Several `using static` (which
        type?), a method of the name the file declares, a name the code
        binds itself (a parameter, a local, a field, a local function), a
        class with a base list or a `partial` class (the member may live
        elsewhere) and a qualified call prove nothing. The namespace is
        matched by its full name, so a nested `namespace A { namespace B {`
        is not found under `A.B`. On a scratch project with `A.Fmt.Render`
        and `B.Fmt.Render`, 1 ambiguous call (2 candidates) became resolved
        (1). This repository's C# (513 calls): 3 calls became external
        (`Round`, `Max`, `Min` under `using static System.Math;`). A first
        version also marked the delegate parameters `map(…)` and `next(…)`
        external; the measurement showed it, and a bound name is now
        excluded, with a test. Test: `mct-lang-csharp/tests/using_static.rs`;
        the corpus snapshot is unchanged.
  - [x] Go: an import of a dotless module path (`module shop`, `import
        "shop/store"`) names a repository package like a domain-rooted one,
        for a plain and an aliased import. The path needs two or more
        elements and a root that is no directory of GOROOT's `src/`
        (`net/http`, `log`, `internal` stay the standard library's), so a
        single-element path and a module named like a standard directory
        are left unproven. On a scratch project with two packages that both
        declare `Trim`, 2 ambiguous calls (2 candidates) became resolved
        (1). Test: `mct-lang-go/tests/local_modules.rs`; the corpus
        snapshot is unchanged.
  - [x] JS/TS: `import { render as draw } from "./b.js"` makes `draw(2)` a
        call to `render` with module `b` as evidence, so it reaches `b.js`
        and never another module's `render`. A default import keeps its
        local name, and a name no single import binds keeps its own. On a
        scratch project with two modules that both declare `render`, the
        aliased call went from unresolved to resolved (1). This
        repository's JS/TS (24744 relations): one relation changes,
        `describeEvent(…)` in the corpus (`import { describe as
        describeEvent } from "../order"`), from no candidate to one, the
        `describe` of `src/order.ts`. The corpus snapshot changes by that
        one relation. Test: `mct-lang-js-ts/tests/aliased_imports.rs`.
  - [x] Rust: `use bbb_lib::render as draw;` makes `draw()` a call to
        `render` with `bbb_lib` as crate evidence, so it reaches that
        crate's item and never another crate's `render`. A `crate::`,
        `self::` or `super::` alias names the original item with no crate
        evidence, a single-segment `use rand as r` names a crate and is
        left alone, and a local binding or declaration of the alias keeps
        its own name. Only a bare call is renamed; type references through
        an alias are unchanged. On this repository's Rust (56243 calls) 99
        calls change, all aliases of `use … as`: 59 from several candidates
        to one, 13 from none to the right candidates, 12 narrowed, 9
        keep one, 6 from none to one. Test:
        `mct-lang-rust/tests/aliased_use.rs`; the corpus snapshot is
        unchanged.
- [x] **D7, reference counts.** A relation resolved elsewhere, or external,
      no longer keeps a symbol alive in dead code: #331.
  - [!] #330 (overview ranking and dashboard counts) needs a migration and an
        ADR. Waiting for the maintainer.
- [x] **D8, `Overrides`** (issue #349). Built from inheritance,
      implementation and type evidence only, never from a shared name.
  - [x] Core `RelationKind::Overrides` and Rust (`impl Trait for T`): 258
        relations on this repository, 186 resolved (each to a same-named
        method of the named trait), 62 external (std traits), 10
        unresolved (third-party traits), 0 ambiguous. Dead code unchanged.
  - [x] Java `@Override`: one relation per direct supertype, plus the JDK
        root (`Object`, `Enum`, `Record`) for `equals`, `hashCode`,
        `toString`, `clone` and `finalize` when the type extends no class.
        On this repository: 49 relations from 43 methods, 15 resolved (each
        to the declaring interface or class), 5 external, 15 unresolved (JDK
        interfaces such as `Runnable`, or a supertype that doesn't declare
        the method), 14 ambiguous. Dead code unchanged.
    - Known limit: a method of an anonymous class has the enclosing type
      as its parent, so when it overrides a method of that same type
      (`new Listener() { … }` inside `Listener`) every such body is a
      candidate and the relation stays ambiguous. An enum constant's body
      no longer has this limit: its methods have the constant as their
      parent (see Block 3), and 12 of the 14 ambiguous relations are now
      resolved, each to the enum's own method. The 2 left are anonymous
      classes.
  - [x] Kotlin `override fun`: same rule, with the supertypes from the
        delegation specifiers (an enum entry's body: the enum; `object : T`:
        `T`) and the root `Any` (`Enum` for an enum class) for `equals`,
        `hashCode` and `toString`. On this repository: 39 relations from 30
        functions, 15 resolved (each to the declaring interface or class), 8
        external, 11 unresolved, 5 ambiguous, all 5 the limit above (members
        of `object : InventoryListener { … }` inside `InventoryListener`, and
        an enum entry's body). Dead code unchanged. `override val` properties
        get no relation yet.
  - [x] C# `override` methods: the one candidate is the base list's first
        entry, since only a base class's `virtual`/`abstract` method can be
        overridden. A class with no base list has the root `object` (a
        struct `ValueType`) for `Equals`, `GetHashCode` and `ToString`; a
        first entry named like an interface (`IShape`) keeps both it and
        `object`. On this repository: 20 relations from 17 methods, 9
        resolved (each to the base class declaring the method), 7 external,
        4 unresolved (`Exception` and other framework bases), 0 ambiguous.
        Dead code unchanged. `override` properties get no relation yet.
  - [x] TypeScript `override` methods: the one candidate is the class the
        class `extends` (TypeScript accepts `override` only there, with no
        implicit root). An `abstract` method signature is now recorded as a
        method of its class, so an override of it can resolve. This
        repository has no TypeScript `override`; the corpus gains one
        symbol (`Observable.get`). Dead code and index size unchanged. A
        class expression's methods get no relation.
  - [x] Python `@override` (PEP 698): one candidate per positional base
        written as a name (`Base[int]` is `Base`), else the root `object`,
        external, only for the methods `object` defines. The decorator
        counts only when every binding of a bare `override` is an import
        from `typing` or `typing_extensions` (the `try`/`except ImportError`
        pair included), or through a module alias of one of them; a
        user-defined `override` gives nothing. A base the syntax can't name
        (`make_base()`) gets no relation and rules out the root. This
        repository and the corpus have no Python `override`: corpus, dead
        code and index size unchanged.
  - [x] C++ `override` member functions: one candidate per base of the
        class (`Base<T>` and `ns::Base` are `Base`), no root. Only the class
        body can write `override`, so an out-of-line definition gets no
        relation; a destructor gets none either (it overrides `~Base`, a
        different name). This repository (the C++ corpus): 11 relations, 10
        resolved, 1 ambiguous (`Product::describe`: see Block 3). Dead code
        unchanged; index size 26,132,480 → 26,128,384 B (page rounding).
  - [x] Property overrides, with the shared `push_property_overrides`
        (same candidates as the language's methods, target kind `field`, no
        root: `Any` and `object` declare no property). Kotlin `override
        val`/`var`, in a body or as a constructor property (corpus +14,
        `OrderEvent`'s data classes); C# `override` properties, indexers
        (`this`) and events, field-like ones too (corpus +7); TypeScript
        `override` fields, where an arrow-valued field is a method and so
        targets a method (corpus unchanged). Measurements in the PR.
  - [x] PHP 8.3 `#[\Override]` methods: one candidate per parent class and
        interface (an interface's: those it extends), resolved through the
        namespace; no root. The attribute counts only when its name resolves
        to the global `Override` (a bare `#[Override]` in a namespace needs
        `use Override;`). A trait's method gets none (PHP checks it where
        the trait is used). This repository and the corpus have no
        `#[\Override]`: corpus, dead code and index size unchanged.
        PowerShell classes override by name only, with no syntax to show it,
        so they get no relation.
- [~] **D9, external and stdlib symbols.** Rust prelude (#318) and Python/JS
      builtins (#319) are done. Host and stdlib globals for the other
      languages are not, except:
  - [x] Lua 5.4 standard globals (basic functions and library tables) a
        file never binds are external, in a bare call (`setmetatable(…)`)
        or through the library table (`math.floor(…)`). Any binding of the
        name in the file (a local, a parameter, a global assignment,
        `function type()`) leaves it unproven, and a file touching `_ENV`,
        `_G` or `setfenv` marks nothing. This repository: 99 calls become
        external; the 19 that had a target were all wrong (another file's
        `local setmetatable`/`floor`/`format` alias, or `Money:max` for
        `math.max`). 5.1-only names (`unpack`, `loadstring`) are left out,
        because projects often define them as globals.
  - [x] Go: `pkg.F(…)` through an import of a standard package (Go 1.24's
        public `src/` packages; `json` for `encoding/json`, `rand` for
        `math/rand/v2`, an alias) is external. `cmd/go` resolves a standard
        path from GOROOT before any module, so no repository directory is
        that import. A name the file uses anywhere other than as a selector
        operand (a local `path := …`, a parameter) is not proven; dot and
        blank imports bind nothing. This repository: 136 calls become
        external; the 16 with a target were all wrong (`strings.Split` →
        `Money.Split`, `time.Now` and `errors.Is`/`Unwrap` ambiguous between
        repo methods). Universe builtins (`len`, `append`) stay unresolved:
        a package-level declaration in a sibling file can shadow them, which
        one file can't rule out. No eval case yet: there is no Go toolchain
        here to run its truth.
  - [x] Java: a call whose receiver type is bound by a single-type
        `java.`/`javax.` import (`import java.util.List;`: `List.of()`,
        `items.add()` on a `List items` field or local) is external. A
        single-type import shadows the package's own types (JLS §6.4.1),
        so a same-package `List` is never the target. Not proven: a name
        the file also declares as a type or type parameter, two imports of
        one name, static and on-demand imports, and `java.lang` names used
        without an import (`Math`, `String`). This repository: 180 calls
        become external; the only one with a target was wrong (`LOG.log` on
        a `java.util.logging.Logger` field → another fixture's `Logger.log`).
        A constructor call of such a type (`new HashMap<>()` under
        `import java.util.HashMap`) is external too; a qualified
        `new java.util.ArrayList<>()` is left to resolution. This
        repository: 28 more calls become external, none had a target.
        JDK supertypes (`implements Comparator<T>`) are not marked yet,
        which leaves their `Overrides` to name resolution.
  - [x] PHP: a call that can only reach a global core function
        (`\strlen()`, or a bare `strlen()` in a file with no namespace and
        no `use function` of it) is external, since a global core function
        is enabled. The list has only PHP 7.0 `Core`,
        `standard`, `date`, `pcre` and `spl` functions and the
        call-like keywords (`isset`, `empty`). Not proven: a bare call in a
        namespace, and a name the file declares itself (a polyfill). PHP 8
        `disable_functions` can permit a core function to be redefined in
        another file; runtime configuration is not visible to the parser. This
        repository: 2 calls become external, almost all of its PHP is
        namespaced. The one with a target was wrong (`count()` in
        `omni-app/web/api.php`, ambiguous between two `count` methods).
        Dead code unchanged. Test: `mct-lang-php/tests/builtins.rs`.
  - [x] C++: a call through `std::` (`std::sort(…)`, `::std::move(…)`,
        `std::make_unique<T>(…)`) is external, since a program may not add
        declarations to namespace `std`. A file that opens `namespace std`
        (a `std::hash` specialization) and a bare call after
        `using namespace std;` prove nothing. A qualified template call is
        now named without its arguments (`make_unique`, not
        `make_unique<Writer>`), as an unqualified one already was. This
        repository: 62 C++ calls become external. The 10 that had a target
        were all wrong (`std::to_string(…)` → the `Quantity.to_string`
        method). Dead code unchanged. Test: `mct-lang-cpp/tests/std_calls.rs`.
  - [x] Rust: `u64::from(x)`, `try_from`, `into`, `try_into` on a primitive
        type no item, `use` or glob of the file shadows is a member call,
        ambiguous even with one candidate. Core's blanket impls
        (`impl<T> From<T> for T`, `TryFrom<U> for T where U: Into<T>`) always
        implement the trait for the primitive too, and a primitive has no
        inherent method, so a repository `impl From<Id> for u64` is one
        candidate among several. Inside a macro's arguments the same
        evidence applies. This repository: 95 calls get the flag; the 11 that
        were resolved, all to the corpus's `impl From<ProductId> for u64`,
        were all wrong (`u64::from(l.on_hand)`, `u64::from(*byte)`) and are
        now ambiguous; the other 84 had no candidate. Dead code unchanged
        (124). Test: `mct-lang-rust/tests/primitive_conversions.rs`.
  - [x] C#: a call whose receiver is a fully qualified name of the framework
        (`System.Console.WriteLine(…)`, `global::System.Math.Max(…)`) is
        external. The name must be identifiers only, rooted at `System` or
        `Microsoft`, with at least two segments; a call or an index in the
        chain, an alias and a simple name (`Console.WriteLine` after
        `using System;`) keep their resolution, because a repository can
        declare its own `Console`. On a scratch project with `Log.WriteLine`
        and `Log.Max` next to the framework calls, 2 ambiguous calls became
        external. Test: `mct-lang-csharp/tests/system_qualified.rs`; the
        corpus snapshot is unchanged.
  - [x] Bash: a call of a shell builtin (`echo`, `printf`, `cd`, `exit`,
        `shift`, `return`, `true`…, 58 names) the file does not define as a
        function is external, so it never reaches another script's function
        of that name. A function the file defines under the builtin's name
        (`echo() { … }`) leaves it unproven, and `source`/`.` stay imports.
        External programs (`git`, `grep`, `sed`) are not marked: a script may
        wrap them. This repository: 784 of 1892 Bash calls become external;
        none of them had a candidate, so no target changes, they only stop
        counting as unresolved. Test: `mct-lang-bash/tests/builtin_calls.rs`;
        the corpus snapshot is unchanged.
  - [x] PowerShell: a call of a built-in cmdlet (`Write-Host`, `Join-Path`,
        `ForEach-Object`, `Test-Path`…, 105 names of the Management, Utility
        and Core modules, any case) the file does not define as a function
        is external, so it never reaches another script's function of that
        name. A function the file defines under the cmdlet's name leaves it
        unproven. Repository functions (`Get-Lines`) and external programs
        (`git`, `gh`) are not marked. This repository: 435 of 911 PowerShell
        calls become external; none had a candidate, so no target changes,
        they only stop counting as unresolved. Test:
        `mct-lang-powershell/tests/cmdlet_calls.rs`; the corpus snapshot is
        unchanged.
- [x] **Evidence on `RelationHit`.** Additive MCP field: #325.

- [~] **Block 1 validation.** `crates/mct-eval/suite-resolution.json` has
      labelled cases. D8 has 4 (Java, Python, TypeScript; each against a
      same-named method in an unrelated class), all correct. D9 has 2 for
      Lua (`setmetatable`, `string.format` next to another file's local
      aliases), both correct; before the fix, 1 wrong and 1 ambiguous. D9
      has 2 for Java (`items.add`, `List.of` under `import java.util.List`
      next to a same-package `shop.List`, checked with `javac` and
      `javap`), both correct; before the fix, 1 wrong and 1 missing. D9
      has 3 for C++ (`std::sort` and `std::to_string` next to `util::sort`
      and `Quantity::to_string`, plus the qualified `util::sort` that must
      stay resolved, checked with `clang++`), all correct; before the fix,
      2 wrong (`std::sort` → `util::sort`, `std::to_string` →
      `Quantity::to_string`). No PHP or Go case: there is no `php` or Go
      toolchain here to run their truth. D9 cases for the other languages
      wait on their fixes. D5 has 2 for
      Python (`cat.find` on `cat: Catalogue` next to `Shelf.find`,
      `opts.get` on a `dict` next to `View.get`, run with CPython), both
      correct; before the fix, 1 wrong and 1 ambiguous. Rust's D5 label
      (`stack.len()` on `stack: &Stack`, next to a free `fn len`) is now
      correct; before, ambiguous. D5 has 2 for C++ (`q.to_string()` on
      `const Quantity& q` and `b->to_string()` on `const Box* b`, each next
      to the other class's `to_string`, checked with `clang++`), both
      correct; before the fix, both ambiguous.

## Block 2: phase 2, SQLite and enriched model

- [x] **2.1 Design.** ADR-034
      (`docs/01-architecture/adrs/034-symbol-details.md`).
- [x] **2.2 Migration.** Migration 16 adds `symbol_details` and
      `symbol_parameters`, with migration tests: #332.
- [x] **2.3 Parsers emit details** (table in
      `docs/02-crates/parsers/symbol-coverage.md`):

  | Language | PR | Notes |
  |---|---|---|
  | Rust | #333 | |
  | Go | #334 | |
  | JS/TS | #335 | |
  | Python | #336 | |
  | Java | #337 | |
  | Kotlin | #338 | |
  | C# | #339 | |
  | PHP | #340 | |
  | C++ | #341 | |
  | Lua | #342 | |
  | Bash | #343 | |
  | PowerShell | #345 | |
  | CSS, HTML, Markdown, XML, XAML | — | Out of scope: they have no declarations with signatures. |

- [x] **2.4 MCP uses the metadata.**
  - [x] `build_context_pack`: uses the stored signature, with the same
        120-character cap as before and only while the file still holds the
        indexed revision. Measured on 48 symbols in 12 languages: full packs
        173,215 → 173,027 approximate tokens, `summary` 13,190 → 12,849; 6 of
        48 packs grow, the ones whose header spans several lines.
        #346.
  - [x] `find_symbol`: a `signature` column (TOON) and ` | header` (text),
        same cap and stale-file rule (issue #347). Measured on 72 names in
        18 languages: TOON 16,336 → 18,061 approximate tokens (+10.6%, about
        24 per call), text 14,575 → 15,694 (+7.7%); median CLI call latency
        within noise.
  - [x] `find_calls`, `find_callers`, `find_references`, `impact_analysis`:
        decided not to add signatures. Their rows are relation sites, not
        definitions, often hundreds per call, and `build_context_pack`
        already gives every related symbol's signature once.
- [x] **2.5 Benchmarks.** SQLite size and coverage measured for each parser
      PR (in each PR body). Before and after the whole stack (`main` at
      e000eb65 against #383), on one machine with other work running, so
      only differences larger than the run-to-run spread are claimed:
  - [x] `mct-eval` main suite (33 cases, 20 timed calls each, two runs per
        version): accuracy 1.000 and MRR 0.917 for both. Response tokens
        7,012 → 7,134 (+1.7%), all from the signatures of 2.4; 16 cases are
        byte-identical. `find_symbol` cases go from 0.003–0.026 ms to
        0.035–0.127 ms p50 (the signature lookup), every other case moves
        less than 0.2 ms.
  - [x] This repository's snapshot, fresh `init`, three interleaved runs:
        SQLite 24.4 → 26.2 MB (+7.5%). Peak RSS (87–100 MB against
        100–101 MB) and time (5.9–7.9 s against 6.6–7.3 s) overlap.
  - [x] `mct call`, seven interleaved runs (the median includes the startup
        incremental check): `find_symbol`, `find_callers`,
        `impact_analysis`, `build_context_pack` and `get_project_overview`
        within 0.01 s of `main` (0.16–0.30 s), peak RSS +0.2–0.6 MB. Response
        bytes grow with signatures: `find_symbol` 156 → 179,
        `find_callers` 448 → 484, `impact_analysis` 8,314 → 8,840.
  - [x] `find_dead_code` was the one regression: 0.33 → 0.79 s median,
        bisected to the per-symbol counting of #322 (0.29–0.49 s before
        that commit, 0.68–0.95 s at it). Both halves of its `UNION` read
        `resolved_names`, which ran its candidate lookups twice;
        materializing it gives 0.63 s with an identical report. Detected
        117 → 122: −2 from #382, and +7 whose only same-named relations
        resolve elsewhere (a Python `renderer`, an HTML `style.css`, a Rust
        `escape_field` in `toon.rs`), which #322 no longer counts.

## Block 3: phase 3, all languages

- [x] Signatures, parameters, types, visibility and modifiers for every
      language with declarations (see 2.3).
- [~] Updated symbol-coverage matrix, then work through the gaps by language
      group (3.1).
  - [x] The score tables had drifted from the checklists that parser PRs
        update (Rust constructs 60% → 98% after the checklist gaps were
        closed, Python, JS/TS, Java and PHP by 1–6 points). They are
        recomputed, and `crates/mct-languages/tests/coverage_scores.rs`
        recomputes them from the checklists on every test run.
  - [x] Re-probe the cells still dated 2026-10-19 (`71ec6d0`): every item
        not marked `[x]`, in all 12 languages, with a release `mct-cli`.
        Stale cells corrected: TypeScript abstract methods are indexed;
        Kotlin `: Base(4)`/`: this(0)` and `@Marker` were `[?]` and give no
        relation (66% constructs, down from 70% because two unverified items
        are now scored); Lua classes, `extends` through `setmetatable`,
        metamethods, variables and duplicates were added by `dc683c35`
        (constructs 54% → 82%). The other cells were confirmed as written.
  - [~] Work through the gaps by language group.
  - [ ] Work through the gaps by language group.
    - [x] Java `package`: a `package a.b;` clause is a `module` named
          `a.b` spanning the file, one per file (not deduplicated), as
          Kotlin's package header, Go's package clause and C#'s namespace
          are. A file with no clause has only its file module. Test:
          `tests/package_module.rs`. Corpus: symbols 432 -> 438, relations
          unchanged at 1055. Repository snapshot (15 Java files): symbols 462
          -> 477 (the 15 packages); the 150 relations found through the 62
          type names are identical before and after; dead code 0 -> 0. Java
          scores 83% -> 85% and 90% -> 95%.
    - [x] C# `const` members: a `const` field is a `constant` of its type, one
          per declarator, as Rust's `const`, C++'s `constexpr` and Kotlin's
          `const val`. `static readonly` and `readonly` stay `field`s (run-time
          values), a local `const` is no symbol, as before. Test:
          `tests/const_fields.rs`. Neither the corpus nor this repository's
          16 C# files declares a `const`, so their snapshots and dead code
          are unchanged: the unit test is the only evidence. C# scores 79% ->
          81% and 30% -> 40% (fields and constants).
    - [x] Java constants: a `static final` field is a `constant` of its
          type, and so is a field of an interface (a `constant_declaration`,
          implicitly `public static final`, which was not indexed at all
          before), one per declarator. A `final` instance field, a `static`
          non-final field and an enum constant stay `field`s. Test:
          `tests/static_final_constants.rs`. Corpus: 3 fields become
          constants (`Orders::INSERT`, `OrderService::LOG`,
          `Money::DEFAULT_ROUNDING`), symbol count unchanged (the corpus has
          no interface constant). Repository snapshot (15 Java files, 462
          symbols): the same 3 become constants; no relation names them, so
          resolution is unchanged; dead code 0 -> 0. Java scores 83% -> 85%
          and 38% -> 50% (fields and constants).
    - [x] Lua nested functions: a named function declared inside another
          (`local function helper()` or `function g()` in a body, an
          anonymous function around it is transparent) has the innermost
          enclosing named function as `parent`, as the Python and JS/TS
          nested functions do. A `function M.x()` or `M:m()` keeps its table.
          It stays a `function`, not a `method`. Test:
          `tests/nested_functions.rs`. Corpus: 3 nested functions gain a
          `start_refresher::`/`packing_slip::` prefix, no relation changes.
          Repository snapshot (19 Lua files, 456 symbols): all 6 calls to
          the 4 nested names stay resolved to the same functions; dead code
          0 -> 0. Lua scores 86% -> 89% and 90% -> 100% (constructs).
    - [x] C# local functions: a `local_function_statement` has the method
          or local function it is declared in as `parent` (a lambda in
          between is transparent; a constructor is a method named after its
          class). It stays a `function`. Test: `tests/local_functions.rs`;
          `corpus.rs` pinned `Rollback` with no parent and now expects
          `PlaceAsync`. Corpus: 3 local functions gain a `Build::`/`Render::`/
          `PlaceAsync::` prefix, no relation changes. Repository snapshot (16
          C# files, 496 symbols): the 28 calls to 5 local-function names
          resolve identically before and after; dead code 0 -> 0. C# scores
          79% -> 81% and 83% -> 89%. PHP is left out on purpose: a PHP
          function declared inside another is global once the outer runs, so
          the outer is not its owner.
    - [x] PowerShell one-line functions: `function F { param($a) $a + 1 }`
          (a statement after `param(...)` on the same line) was a syntax
          error that dropped the whole file. The grammar puts the block in
          an `ERROR` node, so the parser reparses with `;` in the blank
          after it, at the same offsets, and keeps a clean tree only. Test:
          `tests/one_line_param.rs` (also: two real syntax errors are still
          rejected). Corpus unchanged. This repository: the same 2 of 35
          PowerShell files fail before and after (`review-check.ps1:29`,
          ERR-002, a different construct). Recorded in
          `errors/HISTORY.md`; the checklist's FN01 cell is `[x]`.
    - [x] PowerShell comma lists: `Remove-Item a, b -Force` and
          `Remove-Item Env:A, Env:B` (a bare-word list with a blank after the
          comma) were a syntax error that dropped the file (ERR-002). On the
          lines where the grammar reports its error, such a `word, word`
          becomes one word in a same-offset reparse, kept only when clean.
          Test: `tests/comma_lists.rs` (real syntax errors still rejected).
          This repository: PowerShell files that fail 2 of 35 -> 1 of 35
          (the malformed fixture, ERR-003); `review-check.ps1` gives 23
          symbols and 14 relations. ERR-002 is `RESOLVED`.
    - [x] C++ cells re-probed with a current `mct-cli` (`a.cpp` with a macro,
          a `const`, a union, an abstract base, a derived class with a
          mem-initializer, a lambda, `new T()` and `T t;`). Stale cells
          corrected: DA03 (`const int` is a `constant`) and DA07 (`#define`
          is a `constant` or `function`) to `[x]`, and RE03
          (`P_Sub() : P_Base()` gives `calls P_Base`) to `[~]`, as in the
          scored list of `symbol-coverage.md` (a base defined in another file
          gives none). The `checklists/*.md` views were older than that
          list; the scored one already had these. Still open, each
          shown by the probe: FN03 (a lambda bound to a name has no symbol,
          #443), RE05 (`P_Sub : P_Base` is ambiguous between the class and
          its constructor, see the C++ supertype note below), SE03 (`P_St st;`
          gives no reference and `P_St` is reported as dead code, #441) and
          RE02 (`new P_Sub()` is ambiguous the same way). TY02/TY04 stay
          `[~]` by design. Go cells are still to re-probe.
    - [x] Go cells re-probed with a current `mct-cli` (`a.go` with a
          `const`, a `var`, an embedded struct, an embedded interface, a
          composite literal and a function-local closure). The scored list of
          `symbol-coverage.md` already had them as done; the older
          `checklists/*.md` views are brought in line: DA01 (struct fields),
          DA03, DA04, RE02 (`T{}` gives `references T`), RE07 and RE09
          (embedding gives `extends`). SE03 and QU01 stay `[~]`, as in the
          scored list: a composite literal references its type, but a type
          named only in a declaration (`var w Widget`) gets none and is
          reported as dead code. Still open in the probe: FN03 (`f := func()` in a
          function has no symbol) and `var i P_Iface = s` gives no reference
          to `P_Iface` (#442); RE06 (structural implements) is by design.
    - [x] Checklist views synced: `checklists/by-language.md`,
          `by-feature.md` and `by-feature-language.md` were older than the
          scored lists of `symbol-coverage.md` (the page `coverage_scores`
          checks). For the twelve source languages, 48 marks and their notes
          differed (for example Python and JS/TS module constants, Java and
          Kotlin annotations, C# `: base()`); every one now follows the
          scored list, and the per-language, per-feature and summary counts
          are recomputed from the marks. `symbol-coverage.md` and the scores
          are unchanged. Markup languages untouched.
    - [x] Bash `readonly` constants: a file-level `readonly X=1`, or a
          `declare`/`typeset` with `r` in a flag group (`-r`, `-rx`, `-ar`),
          is a `constant`; `export`, `declare -i` and a bare assignment stay
          `variable`s. The `readonly` modifier detail is unchanged. Test:
          `tests/readonly_constants.rs`; `corpus.rs` pinned
          `KNOWN_COMPRESSIONS` (a `readonly -a`) as a variable, the old
          behavior, and now expects a constant. Corpus: 6 variables become
          constants, symbol count unchanged. Repository snapshot (52 shell
          files): 601 symbols before and after, dead code 0 -> 0.
    - [x] Python aliased imports: `from m import f as g` binds `g` to the
          `f` that `m` defines, so a call `g()`, a decorator `@g`, a base
          class `g` and a value use of `g` name `f`, with `m` as module
          evidence; the `Imports` relation names `f` too. A package
          `__init__.py` re-exporting `from .core import f as g` keeps `f`
          alive. A name bound again after the import keeps its own name.
          A call through the re-exported alias (`from pkg import g; g()`)
          stays unresolved: following it needs the other file. Test:
          `tests/aliased_imports.rs` (truth checked with `python3`);
          `corpus.rs` and `parse.rs` pinned the alias as the imported name
          (`m`, `svc`, `SqlRepo`, `dd`) and now expect the original.
          Corpus: symbols and relations unchanged (643, 1504), 5 more
          relations name a definition of another file; the Django
          `ValidationError as DjangoValidationError` stays unresolved in
          the index (module evidence `exceptions`). Repository snapshot (86
          Python files): 1544 symbols, dead code 45 -> 45.
    - [x] CSS statement at-rules with a string prelude: `@source "./";`
          and `@plugin "x";` (Tailwind 4) are valid CSS the pinned grammar
          rejects, which dropped `crates/mct-cli/web-ui/src/styles.css`
          (ERR-023). On the at-rule lines an error covers, the string bytes
          become `x` in a same-offset reparse, kept only when clean. Test:
          `tests/at_rule_strings.rs` (real errors still rejected). This
          repository's 23 tracked CSS files: 2 failures -> 1 (the malformed
          fixture); `styles.css` gives 42 symbols and 6 relations. ERR-023
          is `RESOLVED`; ERR-024 (untracked generated CSS) was not
          re-checked.
    - [x] CSS statement at-rules, any one-line prelude: the pinned grammar
          also rejects `@custom-variant dark (&:where(.dark, .dark *));`,
          `@source inline("underline");` and `@foo bar baz;` (probe: even
          `@foo (&);` and `@foo a(b);` fail). The repair of the entry above
          now blanks the whole prelude, not only its strings, on one-line
          at-rules (`@name ...;`) the grammar reports. Test:
          `tests/at_rule_strings.rs`, extended (real errors still
          rejected). Corpus and this repository's CSS unchanged (all tracked
          files already parse; the malformed fixture still fails).
    - [x] C# supertypes: an `extends`/`implements` entry names a type, so
          the first entry of a class (its base class, unless named like an
          interface) targets a `class` and every other entry an
          `interface`. Before, `class Sq : Base` was ambiguous between the
          class and its constructor `Base(int x)`. Test:
          `tests/supertype_kinds.rs`. Corpus snapshot unchanged. Measured on
          the 17 C# files of this repository (40 supertype relations): 18
          ambiguous -> resolved, each to the class; none newly unresolved,
          dead code 0 -> 0. The checklist's RE05 cell is `[x]`.
    - [x] Java and Kotlin `main`: a Java type declaring the launcher's
          `void main(String[] a)`, `void main(String... a)` or (Java 25,
          JEP 512) `void main()` carries an entry-point hint (`java`,
          `main-method`); so does a Kotlin `object` with `@JvmStatic fun
          main(args: Array<String>)` (or `vararg args: String`, or no
          parameter), or a class whose companion object has one (`jvm`,
          `jvm-static-main`). The type stays a dead-code candidate and
          `find_dead_code` shows `possible_entry_point` next to it. Another
          return type, other parameters, `Main`, or a Kotlin `main` without
          `@JvmStatic` carry no hint. Tests: `tests/main_entry_point.rs` in
          both crates; the Java cases were run with the JDK 25 `java`
          launcher (no `kotlinc` here). Probe: `Tool` and `K` were listed
          with no note, now each carries one. This repository's 31 Java
          and Kotlin files: dead code 0 -> 0.
    - [x] PHP `define('NAME', …)`: a call to the global `define` (also
          `\define`) with a literal name, single-quoted or double-quoted
          without interpolation, declares a `constant` with no parent,
          wherever the call sits, and stays a `calls define` relation. A
          computed or interpolated name, a method or static call named
          `define` give nothing. Test: `tests/define_constants.rs`;
          `parse.rs` no longer pins "define() makes no symbol" (the old
          behavior, replaced by design). Corpus: symbols 418 -> 419
          (`SHELF_STARTED_AT`, used at `console.php:353`), relations
          unchanged. Open PHP gaps: global `$var`, anonymous classes,
          `namespace`.
    - [x] A local import is not also an external one: a parser records a
          local import twice, the path as written and the file it names,
          at the same spot, and `get_dependency_graph` listed the unmatched
          written path (`lib.h`, `./lib.sh`, `app.js`) as external beside
          the edge. The index now drops a written path whose sibling import
          at the same spot has candidates; a proven external and a path
          that resolves to nothing stay external. PHP `require_once
          "lib.php"` and `require_once("lib.php")` record the import too,
          not only `'lib.php'`. Tests: `mct-index`
          `tests/dependency_graph.rs`, `mct-lang-php` `tests/includes.rs`
          (each red without its half). Probe: C++, PHP, Bash, PowerShell,
          CSS, HTML and JS `require` show the edge and no external; ST01 is
          `[x]` for C++, PHP, Bash, PowerShell and MK05 for CSS and HTML.
    - [x] HTML inline event handlers: an `on<event>` attribute
          (`onclick="save()"`, any case) runs its value as JavaScript, so
          each function it calls by bare name is a `calls` relation, scoped
          to a JavaScript `function` (`language`, `kind`). A member call
          (`form.reset()`), a keyword, the name after `new` or `function`,
          text in a string literal and any other attribute call nothing.
          Test: `tests/event_handlers.rs` (HTML, JS and CSS parsers in one
          index; a same-named CSS rule never matches). Probe: `clicked` in
          `app.js`, called only from `onclick`, was dead code and is now
          resolved; `neverUsed` stays a candidate. This repository's 56
          HTML and JS files (bundles excluded): dead code 0 -> 0.
    - [x] JS/TS dynamic import bindings: `const m = await
          import("./lazy")` binds `m` to the module and `const { load } =
          await import("./lazy")` binds `load` to its export, as a static
          `import * as` / `import { }` does, and so does the one parameter
          of `import("./lazy").then((m) => …)`. Calls through them carry
          the module as evidence and resolve to `lazy`'s definition, never
          a same-named one elsewhere. A promise kept without `await`, a
          renamed destructuring and a name bound again get no evidence.
          Test: `tests/dynamic_imports.rs` (red before, green after; each
          case run with Node 24).
    - [x] CSS custom properties and `@keyframes`: each custom property
          declaration (`--brand: red`) is a `variable` symbol and each
          `@keyframes spin` an `animation` symbol (also inside Tailwind's
          `@theme`). `var(--brand)`, fallbacks included, references the
          variable, and each name in an `animation` / `animation-name` value
          references the animation, scoped by `kind` so a same-named rule
          (`.fade`) never matches. Animation keywords (`infinite`, `ease`)
          reference nothing. Tests: `tests/custom_properties.rs`; the corpus
          snapshot gains 283 symbols and 521 references (keyframe names
          only, no keyword).
    - [x] Go fields, constants and variables: each named struct field is a
          `field` of the struct (an embedded one is none), each package-level
          `const` / `var` name, grouped or not, a `constant` / `variable` of
          the package, with signature and exported-name visibility. So that
          these names don't widen call matches, a call now carries its
          syntax evidence: a bare `f()` is qualified by this file's package
          unless `f` is a local; `v.f()` on a value whose type isn't proven
          targets a method; `pkg.F()` through an unaliased repository import
          ending in `pkg` is qualified by `pkg`; an import path names a
          module only. Tests: `tests/fields_and_values.rs`,
          `tests/call_evidence.rs`. Corpus: 291 -> 463 symbols. Repository
          snapshot (Go, 861 relations; 138 fields, 24 constants, 14
          variables added): 7 ambiguous -> resolved (`Describe(&b, err)`,
          `store.Open()`, `billing.Log(…)`); 3 unresolved -> resolved (calls
          of func-typed fields through a proven receiver type, as
          `p.Jitter(d)`); 1 resolved -> unresolved (`cmd.run(…)`, a
          func-typed field of an unproven receiver that matched the function
          `main.run`); none newly ambiguous. Dead code 122 -> 122.
    - [x] Python module values and class attributes: each name a
          module-level assignment binds first is a `variable` (`constant`
          when annotated `Final`); a class-body assignment or annotation is a
          `field` of the class (dataclass and `Enum` members too). `_`,
          attribute and subscript targets declare nothing, and `self.x` is
          still no symbol. So that these names don't widen call matches: a
          call, decorator or base naming something the file neither imports
          nor binds targets this file; a class attribute hides an import only
          in its class body; `from pkg.util import x` carries `util` as
          module evidence; `v.m()` on a local or a non-name value of unstated
          type must be a method. Tests: `tests/module_values.rs`,
          `tests/name_evidence.rs`. Corpus: 400 -> 570 symbols, relations
          unchanged. Repository snapshot (Python, 7323 relations; 140 fields
          and 204 variables added): 46 unresolved -> resolved and 10
          ambiguous -> resolved, all correct but one (`DEFAULT_LOAN_DAYS`,
          `CSV_CONFIG` through imports, `toml_reader` in its own file; the
          wrong one is `library/cli.py` `int(…)`, in a `from … import *` file,
          now matching a fixture variable `int`); 17 resolved or ambiguous ->
          unresolved, every one a wrong match before (`path.stat()` to
          `agent_bench.stat`, Django's `render` to `Report.render`); 121
          resolved -> ambiguous, all `v.m()` method calls, 62 of them to a
          method in another directory (`dict.values()` to
          `Repository.values`, `open(…).close()`), 59 in the same directory
          (`ctx.echo(…)` to `Context.echo`). Dead code 122 -> 122.
    - [x] Python module builtin literals: `X.m()` on a name the file binds
          once, at module level, to a builtin literal (`TABLE = {}`), that no
          import, `import *` or `def`/`class` can bind, is `external`, as on
          a local `rows = []`. Test: `tests/name_evidence.rs`. Repository
          snapshot (Python, 7323 relations): 8 unresolved -> external and 9
          ambiguous -> external (`STACK_CONFIG.keys()`, `SCENARIOS.get(…)`;
          each receiver checked as a module dict literal), nothing else
          changed. Dead code 122 -> 122.
    - [x] Python `self.x` fields (#412, ADR-036): the first `self.x = …` in
          a method is a `field` of the class. `RelationTarget::not_field`
          (migration 17) lets a parser rule out a field as the target;
          Python sets it on `v.m()` and `@v.m` whose receiver class is not
          proven, unless `v` is the method's own `self`. Tests:
          `tests/self_fields.rs`, `tests/name_evidence.rs`,
          `schema::tests::not_field_migration_rules_out_only_fields`.
          Repository snapshot (Python, 7323 relations): 117 new fields, 3
          unresolved -> resolved, each a `self.f()` call on a field holding a
          callable (`self._key(item)`, `self._build()`); the 6 wrong matches
          of the draft (`CSV_CONFIG.items()` to `Page.items`,
          `@admin.action` to `AuditRecord.action`) stay unresolved. Other
          languages unchanged. Dead code 122 -> 122.
    - [x] Go embedding: an embedded struct field (`Base`, `*Base`,
          `pkg.Base`, `List[T]`) and an interface element naming one type
          (`Reader`, `io.Writer`, which must be an interface) are an
          `extends` of the embedding type; a union or `~T` element gives
          none. A bare name is qualified by the package, `pkg.T` is external
          through a standard package and qualified by `pkg` through an
          unaliased repository import. Test: `tests/embedding.rs`. Corpus:
          835 -> 838 relations. Repository snapshot (Go, 861 -> 864
          relations): 3 new `extends`, all resolved to the embedded type
          (`Service` -> `Store`, `Transaction` -> `Meta`, `Meta` -> `Tags`).
          Dead code 122 -> 122.
    - [x] Go composite literals: `T{…}`, `&T{…}`, `pkg.T{…}` and
          `T[int]{…}` reference `T`, with an embedded type's evidence; a
          slice, map or elided-type literal references nothing. Test:
          `tests/composite_literals.rs`. Corpus: 838 -> 917 relations.
          Repository snapshot (Go, 864 -> 946 relations): 77 new
          `references`, each resolved to a struct of the package its
          qualifier names, and 5 external (`time.Time{}`). Dead code
          122 -> 122.
    - [x] C++ constant globals: at namespace scope, `const`/`constexpr`
          on a name or an array (`const int A`, `const int C[]`), a pointer
          that is itself `const` (`char* const q`) and a `constexpr` pointer
          are a `constant`; a pointer to const, a reference and `constinit`
          stay a `variable`, a class member a `field`. Test:
          `tests/const_globals.rs`. Corpus: 4 `variable` -> `constant`
          (`kMaxNameLength`, `kSkuPrefix`, `kSchemaVersion`, `kSep`).
          Repository snapshot (C/C++, 6059 symbols, 542 relations): the same
          4 kinds change, nothing else. Dead code 122 -> 122.
    - [x] Lua instance fields: the first `self.x = …` in a colon method
          `function T:m()` (or a closure inside it) is a `field` of `T`,
          unless `T` already declares `x`. An explicit `self` parameter, a
          `local self = setmetatable({}, T)` constructor or a plain function
          declares none: `self`'s table is not known there. Test:
          `tests/self_fields.rs`. Corpus: 410 -> 417 symbols, relations
          unchanged. Repository snapshot: Lua fields 28 -> 35 (the corpus is
          the only Lua), relations unchanged, dead code 122 -> 122.
    - [x] PHP global variables: the first `$x = …` at file scope (in a
          namespace or a top-level block too) is a `variable` named without
          `$`, with no parent, as PowerShell's are; a function, method,
          closure or class body has its own scope, and a superglobal, `$$x`,
          a property, an element or a destructuring pattern declares none. So
          that these names don't widen call matches, a bare `f()` targets a
          function only (a variable is called as `$f()`). Test:
          `tests/global_variables.rs`. Corpus: 418 -> 420 symbols (`$clock`,
          `$out` in `console.php`), relations unchanged. Repository snapshot
          (PHP, 1184 relations): 3 variables added; 7 bare `count(…)` calls
          inside a namespace, ambiguous between the methods
          `InMemoryRepository.count` and `Collection.count`, are now
          unresolved (each is PHP's `count`, which no function of the
          repository declares); nothing else changed. Dead code 123 -> 123.
    - [x] TS enum members: each member of `enum`, `const enum` or `declare
          enum` (`A`, `B = 2`, `'c-d' = 3`) is a `field` of the enum, the
          property `E.A` the enum object has at run time (as a Java, Kotlin
          or PHP enum constant is a field); a computed or numeric name
          declares none, and a call in a member's value is a call from the
          enum. A type annotation can't name a field or an enum member, so
          every TS type reference now sets `not_field`; without it, `: Paid`
          became ambiguous between `interface Paid` and the corpus member
          `State.Paid`. Test: `tests/enum_members.rs`. Corpus: 307 -> 318
          symbols, relations unchanged. Repository snapshot (JS/TS, 24397
          relations): 11 fields added, no relation changed. Dead code
          123 -> 123.
    - [x] TS interface members: a method signature (`total(): number`) is
          a `method` and a property signature (`readonly id: string`) a
          `field` of the interface, each with its signature; overloads give
          the first one only, and a call, construct or index signature, a
          computed or numeric name or a member of a nested object type
          declares none. A value typed by an interface (`cart: Cart`) now
          reaches the signature in `cart.total()`. So that the new names
          don't widen name matches: a bare `f()` and a call on a name that
          is no local (`performance.now()`) or on `this` outside a class set
          `not_field`, and a bare call to a local (`onSaved()` on a
          destructured parameter) can reach a function of the file only,
          never a method. Test: `tests/interface_members.rs`. Corpus:
          318 -> 402 symbols, relations unchanged in number. Repository
          snapshot (JS/TS, 24397 relations): 225 fields and 20 methods
          added; 32 ambiguous and 2 resolved calls, all `x.now()` or
          `Array.from` that had matched a corpus method, are now
          unresolved; 4 unresolved become resolved (`bridge.source`,
          `bridge.cancel`, `StockSource.levels`, `ExchangeRates.rate`, each
          on a value of the interface's type); 50 unresolved member calls
          on an untyped local (`bridge.save()` in the bundles and tests)
          become ambiguous with the interface method; a private `this.#e()`
          in `notes.js` resolves to its same-file method instead of being
          ambiguous with a field of `review.js`; 130 ambiguous calls keep
          their status with a changed candidate list. Dead code 123 -> 123.
    - [x] Python lambdas bound to a name: `f = lambda x: …` at module
          level is a `function`, in a class body a `method` (its first
          parameter the receiver), as a JS arrow bound to a `const` is; the
          signature is the binding up to the body (`f = lambda x`) and a
          call in the body is a call from it. A lambda among several targets,
          annotated, or inside a function declares nothing new. Test:
          `tests/lambda_functions.rs`. Corpus unchanged. Repository snapshot
          (Python, 1529 symbols, 7323 relations): no change, since no file
          binds a lambda to a name. Dead code 123 -> 123.
    - [x] Python enums: a class that subclasses a base of the standard
          `enum` module (`Enum`, `IntEnum`, `StrEnum`, `Flag`, `IntFlag`) is
          an `enum`, its assigned members staying `field`s of it. The base
          counts only when the file proves it is the standard one: a bare
          name only `from enum import …` binds, or the base on a module alias
          of `enum`; a base named `Enum` from a relative or other import, a
          local class or a later assignment leaves a `class`. Test:
          `tests/enum_classes.rs`. Corpus: `Genre` and `MembershipTier`
          become `enum`, nothing else changes. Repository snapshot (Python,
          7323 relations): the same 2 kinds change, no relation changes.
          Dead code 123 -> 123.
    - [x] Kotlin enum kind: an `enum class` is an `enum` (an `enum` class
          modifier or an enum body, so the annotated one-entry form the
          grammar misreads counts too); entries stay `field`s and members
          keep their kinds. Test: `tests/enum_classes.rs`. Corpus:
          `Currency`, `Scope`, `State`, `VatCategory` become `enum`, nothing
          else changes. Repository snapshot (Kotlin, 806 relations): the
          same 4 kinds change, no relation changes. Dead code 123 -> 123.
    - [~] Go func values: a package-level `var f = func(…) {…}` (one
          name, no type, one function literal) is a `function` with the
          signature `var f = func(…) result`, and the literal's body is
          owned by it; `f := func() {}` inside a function still has no
          symbol. Test: `tests/func_values.rs`. Repository snapshot (Go, 946
          relations): no symbol or relation changes. Dead code 123 -> 123.
    - [x] PowerShell classes and enums: a `class` is a `class`, its
          properties `field`s and its methods and constructors `method`s
          (each owns its body's commands); an `enum` is an `enum` with its
          members as `field`s. A command's target must be a `function`, so
          a bare `Reset` never reaches a method `Reset`. This reverses the
          old "By design" exclusion in the crate docs. Class bases and
          `[Type]` literal uses are still no relations. Test:
          `tests/classes.rs`. Corpus: 82 -> 103 symbols, 261 relations
          unchanged. Repository snapshot (PowerShell, 817 relations,
          re-measured with `init --force`): 499 -> 520 symbols (the
          corpus copy's 2 classes, 1 enum, 12 fields, 6 methods), no
          relation changes. Dead code 123 -> 123.
    - [x] PowerShell constructor calls: `[Location]::new(…)` and
          `New-Object Location` (`-TypeName` too) give `calls Location`,
          and only a `class` can be the target. A dotted or generic type
          (.NET's), another static member (`[math]::Abs`) and `New-Object
          -ComObject` give none. Test: `tests/constructor_calls.rs`.
          Corpus: 261 -> 266 relations, the 5 constructions of `Location`
          and `CycleCount`. Repository snapshot (PowerShell, re-measured
          with `init --force`): 817 -> 822 relations, the corpus copy's 5
          constructions, all resolved. Dead code 123 -> 123.
    - [x] PowerShell class bases: as in C#, a class's first base is
          `extends` (its target must be a `class`) unless it is named like
          `IFoo`, and the rest are `implements` (an `interface` target; a
          script declares none, so they stay unresolved). Test:
          `tests/class_bases.rs`. Corpus: no bases, no changes. Repository
          snapshot (PowerShell, 817 relations): no changes. Dead code
          123 -> 123.
    - [x] Kotlin class-body ownership: a primary constructor's parameter
          defaults, property initializers, `init` blocks and secondary
          constructor bodies run as the class is built, so their calls
          come from the class, no longer from the file module. Test:
          `tests/class_body_calls.rs`. Corpus: 34 calls change owner, from
          the file to their class, with the same targets and resolutions.
          Repository snapshot (Kotlin, 806 relations, re-measured with
          `init --force`): 53 calls change owner, no target or resolution
          changes. Dead code 123 -> 123.
    - [!] Kotlin constructors as symbols: shelved. A constructor `method`
          named after its class adds a second candidate to every bare
          `B(…)` call, so 53 corpus calls go from resolved to ambiguous.
          Java (31) and C# (26) corpus calls already have that ambiguity.
          A fix needs the index to tell a constructor from its class (a
          view change, which needs an issue first). Decision pending.
    - [x] C# record positional parameters: each `parameter` of a
          `record P(int X)` is a public `field` `X` of the record (the
          generated property), with `int X` as signature, unless the body
          declares a member `X`. A class or struct primary-constructor
          parameter stays no member. A field is never the target of
          `new T()`. Test: `tests/record_parameters.rs`. Corpus: 454 -> 476
          symbols; 5 `new Price(…)` calls ambiguous -> resolved, 3 ambiguous
          calls lose a field candidate. Repository snapshot (C#, 692
          relations, re-measured with `init --force`): 496 -> 518 symbols,
          the same 5 calls ambiguous -> resolved and 3 calls that lose a
          field candidate. Dead code 123 -> 123.
    - [x] Python nested functions: a `def` inside a function or method is a
          `function` whose parent is that function or method, as a Rust
          nested fn is. A `def` in a class body stays a `method` of the
          class. Test: `tests/nested_functions.rs`. Corpus: 1506 relations,
          no resolution changes (17 candidates now name their enclosing
          function). Repository snapshot (Python, 7323 relations, with
          `init --force`): no resolution or owner changes; 46 candidates
          now name their enclosing function. Dead code 123 -> 123.
    - [x] JS/TS nested functions: a `function` declaration or a function
          value (`const show = () => …`) inside a function or method body
          is a `function` whose parent is that function or method. A
          bare call to it keeps this file as evidence: a function's
          parent is no type. Test: `tests/nested_functions.rs`. Corpus:
          1005 relations, no resolution changes (20 candidates now name
          their enclosing function). Repository snapshot (JS/TS, 24397
          relations, with `init --force`): no resolution or owner changes;
          582 resolved and 2222 ambiguous relations now name an enclosing
          function among their candidates. Dead code 123 -> 123.
    - [x] Rust impl owner: `impl Tr for T` is now `T implements Tr` when
          the file declares one struct, union or enum `T` (before or after
          the `impl`, generic arguments and path ignored). A `T` from
          another file, or two of that name here, leaves the file module as
          owner. Test: `tests/impl_owner.rs`. Corpus: 19 `implements`
          change owner, from the module to their type. Repository snapshot
          (Rust, 96923 relations, with `init --force`): 136 `implements`
          change owner (126 to a struct, 10 to an enum), no target or
          resolution changes. Dead code 123 -> 123.
    - [x] PowerShell type literals: a `[T]` other than `[T]::new()`'s
          (`[StorageZone]::Frozen`, `[Location] $x`, `[OutputType([T])]`,
          a method's return and parameter types) is `references T` when
          this file declares one class or enum `T` (any case), pinned to
          this file and to that kind, so a method named like the type is
          never a candidate. A script class is visible in another file
          only through `using module`, so other names (`[string]`,
          `[IO.File]`) give no relation. Test: `tests/type_literals.rs`.
          Corpus: 266 -> 274 relations. Repository snapshot (PowerShell,
          with `init --force`): 822 -> 830 relations, all 8 resolved.
          Dead code 123 -> 123.
    - [x] C# static-class qualifier: `Helpers.Format(x)`, with a
          capitalized qualifier that is no local or field, also
          `references Helpers`, whose target must be a `class` (`static`
          is class-only), so the class is no longer dead code for that use
          and a method named like it is never the target. A struct,
          delegate or BCL qualifier stays unresolved; none is marked
          `external`. Test: `tests/static_qualifier.rs`. Corpus: 72 new
          references, 34 resolved, 38 unresolved (`Math`, `Console`,
          `Task`, the struct `Sku`, …). Repository snapshot (C#, with
          `init --force`): 692 -> 767 relations, 36 resolved, 39
          unresolved. Dead code 123 -> 123.
    - [x] Lua nested table classes: `W.Widget.__index = W.Widget`
          promotes the nested table `Widget` of `W` to a `class`, as
          `T.__index = T` does for a file-level table. Only that
          self-referencing idiom counts; a nested `setmetatable` binding
          stays `module`. Test: `tests/nested_classes.rs`. Corpus: no
          nested classes, no changes. Repository snapshot (Lua, 410
          relations, with `init --force`): no changes. Dead code 123 ->
          123.
    - [x] Lua class qualifiers: a call's qualifier (`Animal.new()`,
          `Animal:speak()`, `W.Widget.make()`) references the class it
          names when the same file declares that class and no local,
          parameter or `require` binding shadows the first name. Another
          file reaching the class through `require` still gets no
          reference: it would need the module's returned table, so a
          nested table there stays unknown. Test:
          `tests/nested_qualifier.rs`. Corpus: no class is used as a
          qualifier in its own file, no new relations (375). Repository
          snapshot (Lua, 410 relations, with `init --force`): no changes.
    - [x] C++ declaration types: the type of a declaration, a field, a
          parameter or a return type (`Point p;`, `Point make(Count n)`)
          references the class, struct, enum or alias the same file
          declares once, pinned to this file and that kind; a `std::` type
          is an external reference. A template parameter (`T`) and a
          "parameter" of a prototype-like local (`std::lock_guard g(m_);`)
          give nothing. A type declared only in another file gives no
          relation: an unpinned by-name match reached 104 methods on the
          corpus (`fs::path` -> `FileStore::path`), so it waits for a
          type-only target (#440). Test: `tests/type_uses.rs`. Corpus
          snapshot: 515 -> 809 relations. Repository snapshot (C++, with
          `init --force`): 542 -> 838 relations, 118 resolved (all to a
          type of the same file), 178 external. Dead code 123 -> 123.
    - [x] Go declaration types: the type of a `var`/`const`, a parameter,
          a result and a struct field (`var c Cart`, `func f(c *Cart)
          (Money, error)`), unwrapped through `*T`, `[]T`, `map[K]V`,
          `chan T`, `func(T) U` and generic arguments, references that type
          with the composite-literal evidence: a bare name is a declaration
          of this package (`qualifier`), `pkg.T` is external through a
          standard package and a declaration of `pkg` through an unaliased
          repository import. Predeclared types (`int`, `error`), type
          parameters (`T`) and aliased or unknown packages give nothing.
          Test: `tests/declaration_types.rs`. Corpus snapshot: 917 -> 1298
          relations; corpus index: 384 resolved (all struct, alias or
          interface), 76 external, 0 ambiguous, 0 unresolved. Repository
          snapshot (Go, with `init --force`): 946 -> 1328 relations, +311
          resolved (all to a type), +71 external. Dead code 123 -> 123.
    - [x] C++ named lambdas: `auto f = [](int x) { … };` is a `function`
          of the namespace, or owned by the enclosing function in a body
          (so `local()` resolves), with the binding up to the body as
          signature and the lambda's parameters; the calls in its body are
          its own. A data member holding a lambda stays a `field`; an
          argument or immediately invoked lambda declares nothing. Test:
          `tests/named_lambdas.rs`. Corpus: its only lambda is invoked at
          once, no changes. Repository snapshot (C++, with `init --force`):
          no changes. Dead code 123 -> 123. C++ scores 86% -> 89% and
          88% -> 100%.
    - [x] Kotlin named lambdas: `val f = { x: Int -> … }` and `val f =
          fun(…) { … }` outside a class body are a `function`, top-level
          or owned by the enclosing function (so `local()` resolves), with
          the binding up to the body as signature and the lambda's
          parameters (unknown for a bare `{ … }`, which may take `it`).
          The lambda's calls are its own. A class property holding a
          lambda, a delegated, extension or destructured property stays
          as it was. Test: `tests/named_lambdas.rs`. Corpus: no named
          lambdas, no changes. Repository snapshot (Kotlin, with `init
          --force`): no changes. Dead code 123 -> 123. Kotlin scores
          80% -> 83% and 72% -> 83%.
    - [x] C# named lambdas: a local bound to a lambda or an anonymous
          method (`Func<int, int> f = x => …;`, `Action f = delegate {
          … };`) is a `function` with no parent, like a local function,
          with the declaration up to the body as signature and the
          lambda's parameters (an implicit `x` by name only). The lambda's
          calls are its own, so `f(2)` resolves. A field holding a lambda
          stays a `field`, a lambda passed as an argument declares
          nothing, and another declarator of the same statement stays a
          plain local. Test: `tests/named_lambdas.rs`. Corpus: no named
          lambdas, no changes. Repository snapshot (C#, with `init
          --force`): no changes. Dead code 123 -> 123. C# scores 84% ->
          87% and 83% -> 94%.
    - [x] C# `using` aliases: `using Alias = Target;` imports no symbol
          called like the alias (the namespace import only; a tuple target
          nothing), `new Alias()` constructs the target (external under
          `System`/`Microsoft`) and `Alias.M()` is qualified by and
          references the target. `new M.Alias()` and a `global using`
          alias are left as before. The alias as a `type_alias` symbol
          is a model limit: a prototype turned a resolved `new Money()`
          in another file ambiguous, since a symbol cannot be kept out of
          other files' name matching (#446). Test:
          `tests/using_alias.rs`. Corpus 751 -> 749 relations (wrong
          `imports Money`, `imports Table` gone; `new Table()` calls
          `List`, external). Repository snapshot (C#, with `init
          --force`): 767 -> 764, the same 3 edges plus the depgraph
          fixture's `imports M`; no new resolution. Dead code 123 -> 123.
      - [x] The alias is a `type_alias` symbol (#446, ADR-042): a parser
            lists symbols only its own file can name in
            `ParsedFile::file_scoped`, stored as `symbols.file_scoped`
            (migration 25), and `relation_candidates` offers them only to
            relations of that file. A `global using` alias stays no symbol.
            Test: `tests/using_alias.rs`
            (`an_alias_is_a_file_scoped_symbol_other_files_never_match`:
            another file's `new Money()` stays resolved to the class).
            Corpus 476 -> 478 symbols. Repository snapshot (C#, with
            `init --force`): 3 alias symbols; 4 same-file `Table` type
            uses go from unresolved to resolved to the alias, and a
            same-file `Money` reference gains its alias as a candidate. No
            other file's relation changed.
    - [x] Go aliased imports: an aliased domain-rooted import (`db
          "example.com/app/database"`) proves the package lives under the
          path's last directory, whatever its `package` clause says. So
          `db.F()` (when nothing local declares `db`), a declared type
          `db.Conn`, an embedded `db.Conn` and a literal `db.Conn{}` pin
          their target to `database/` (`RelationTarget::module`), never a
          same-named declaration elsewhere. A blank or dot import binds no
          name. Test: `tests/aliased_imports.rs` (resolution and dead
          code); `call_evidence`, `composite_literals`,
          `declaration_types` and `embedding` pinned "an aliased import
          proves nothing" and now show the directory evidence. Corpus: no
          changes (its one aliased package has no directory in the
          corpus). Repository snapshot (Go, with `init --force`): no
          changes. Dead code 123 -> 123. Go feature score 60% -> 70%;
          areas Search 60% -> 70%, Quality 25% -> 50%.
    - [x] Python properties: a `@property` (or `@cached_property`,
          `@functools.cached_property`) getter is one `field` of its
          class, as in C# and Kotlin, with the getter's `def` as
          signature; `@x.setter` / `@x.deleter` / `@x.getter` of a
          property the class declared earlier add to its range and calls
          instead of a second row, and their decorator references nothing
          (before: `references setter`). A setter of an inherited
          property stays a `method`. Test: `tests/property_accessors.rs`;
          `tests/corpus.rs` pinned "three methods of one name" and now
          checks one field. Corpus 1507 -> 1504 relations (the 3
          `setter`/`deleter` references), 9 properties become fields.
          Repository snapshot (Python, with `init --force`): 7323 ->
          7320, the same 3; `today.weekday()` (a `datetime` method) was
          ambiguous over the 3 property rows and is now unresolved. Dead
          code 123 -> 123. Python scores 90% -> 91% and 94% -> 100%.
    - [x] JS/TS class accessors: `get x()` / `set x()` in a class body
          are one `field` `x`, as in C#, Kotlin and Python, with the
          first accessor as signature, spanning both and owning their
          calls (before: two `method` rows). A typed getter or setter
          parameter types the field, so `this.total.compareTo()` reaches
          `Money.compareTo`. An object literal's accessor stays a
          `function`. Test: `tests/class_accessors.rs`; `tests/corpus.rs`
          pinned "getters are methods" and now checks a field. Corpus: 15
          getters become fields, relations unchanged. Repository snapshot
          (JS/TS, with `init --force`): 24397 relations either side; 14
          getters become fields; `order.ts:184 compareTo` ambiguous ->
          resolved; 3 `current()` calls in the minified `review.js` were
          ambiguous over the `PickSession.current` getter and are now
          unresolved. Dead code 123 -> 123. JS/TS scores 88% -> 89% and
          88% -> 94%.
    - [x] Lua nested `setmetatable` classes: `W.Dog = setmetatable({},
          { __index = W.Animal })` at file level declares the class `Dog`
          of `W` (before: nothing), as the plain-name form does, and
          `extends Animal` is pinned to this file when it declares `Animal`
          in `W` (before: ambiguous with any `Animal` elsewhere). The
          cross-file `require` qualifier gap is relabelled a model limit:
          which table another file returns is not visible to a one-file
          parser. Test: `tests/nested_setmetatable.rs`. Corpus: no changes.
          Repository snapshot (Lua, with `init --force`): no changes. Dead
          code 123 -> 123. Lua scores 86% -> 89% and 75% -> 100%.
    - [x] Lua instance fields: an instance built by `setmetatable({…},
          T)` (or `{ __index = T }`), `T` a class of this file and
          `setmetatable` the global or `local setmetatable = setmetatable`,
          gives `T` a `field` for each named key and each `o.x = …` through
          its local (`local self = setmetatable({}, T)`); `o:m()` is
          qualified by `T`, and `o.f()` / `self.f()` when `T` declares `f`
          in this file. Test: `tests/instance_fields.rs`;
          `tests/self_fields.rs` pinned "`local self` gives no field" and
          now expects `owner`. Corpus: 417 -> 433 symbols (22 fields, 6 of
          them moved to the constructor line they are first written on),
          relations unchanged. Repository snapshot (Lua, with `init
          --force`): 35 -> 52 fields; `self.loader()` unresolved ->
          resolved (`Cache.loader`), `self:record()` ambiguous -> resolved
          (`Order.record`), and 2 `self.clock()` calls that resolved to
          `fake_clock.clock` now resolve to the `Limiter.clock` field they
          call. Dead code 123 -> 123.
    - [x] C++ out-of-line base constructors (docs only): the gap row for
          `B::B() : A(1)` in a `.cpp` whose class is in a header is
          relabelled from "Not implemented" to "Model limit". The parser
          sees one file, and no relation can say "a base if the class has
          one" for the index to settle; Lua's cross-file `require`
          qualifier row got the same label in #451.
    - [x] Python string literals: each fixed fragment of a string (the
          text between f-string holes) goes through the shared prose filter
          into `ParsedFile::literals`, so a `hybrid_search` `"quoted"`
          query finds Python messages, as it does Rust's. Escapes are
          resolved unless the string is raw, and `{{` of an f-string reads
          as `{`. A docstring, or any string standing alone as a statement,
          is documentation and is skipped. Test: `tests/literals.rs`
          (parser and `search_literals`). Corpus: no changes (the snapshot
          does not render literals). Repository snapshot (with `init
          --force`): 0 -> 1314 Python literals; relations unchanged (7320);
          the database file is the same size (39,493,632 bytes). Dead code
          123 -> 123. Python feature score 85% -> 95%; area Search 80% ->
          100%.
    - [x] JS/TS string literals: each run of fixed text of a string or
          template literal (between `${…}` holes) goes through the shared
          prose filter into `ParsedFile::literals`, escapes resolved. A
          directive (`"use strict"`) or other string statement is skipped,
          and so is a JSX `className` / `class` value (a CSS class list).
          The walk is now `mct_tree_sitter::collect_literals`, shared with
          Python, whose test is unchanged. Test: `tests/literals.rs`
          (parser and `search_literals`). Corpus: no changes. Repository
          snapshot (with `init --force`): 0 -> 2854 JS/TS literals, Python
          still 1314; relations unchanged (24397); database file 39,493,632
          bytes either side. Dead code 123 -> 123. JS/TS feature score 80%
          -> 90%; area Search 80% -> 100%.
    - [x] Go string literals: each interpreted or raw string goes through
          the shared prose filter into `ParsedFile::literals`, through
          `mct_tree_sitter::collect_literals`; escapes are resolved unless
          the string is raw. A struct field tag (`json:"id"`) is metadata,
          not a message, and is skipped. Test: `tests/literals.rs` (parser
          and `search_literals`). Corpus: no changes. Repository snapshot
          (with `init --force`): 0 -> 99 Go literals, other languages
          unchanged; Go relations unchanged (1328, no resolution changes);
          database file 39,493,632 bytes either side. Dead code 123 -> 123.
          Go feature score 70% -> 80%; area Search 70% -> 90%.
    - [x] Java string literals: each string literal or text block goes
          through the shared prose filter into `ParsedFile::literals`, via
          `mct_tree_sitter::collect_literals`, escapes resolved and split at
          a string template's `\{…}` holes. Test: `tests/literals.rs`
          (parser and `search_literals`). Corpus: no changes. Repository
          snapshot (with `init --force`): 0 -> 40 Java literals, other
          languages unchanged; Java relations unchanged (968, no resolution
          changes); database file 39,493,632 bytes either side. Dead code
          123 -> 123. Java feature score 65% -> 75%; area Search 80% ->
          100%.
    - [x] Kotlin string literals: each run of fixed text of a string or
          raw string (between `$x` / `${…}` templates) goes through the
          shared prose filter into `ParsedFile::literals`, escapes resolved
          unless raw. kotlin-ng gives a plain string's `$name` no
          interpolation node (a `$` fragment before the name), so the
          shared walk gains `LiteralGrammar::dollar_names` to read it as a
          template; a `$` before no name (`$ 5`) stays text. Test:
          `tests/literals.rs` (parser and `search_literals`); the other
          languages' literal tests are unchanged. Corpus: no changes.
          Repository snapshot (with `init --force`): 0 -> 48 Kotlin
          literals, none holding a `$name`; other languages' literal rows
          identical; Kotlin relations unchanged (806, no resolution
          changes); database file 39,493,632 bytes either side. Dead code
          123 -> 123. Kotlin feature score 65% -> 75%; area Search 80% ->
          100%.
    - [x] C# string literals: each run of fixed text of a plain,
          verbatim (`@"…"`), raw (`"""…"""`) or interpolated (`$"…"`,
          `$@"…"`, `$"""…"""`) string, between `{…}` holes, goes through
          the shared prose filter into `ParsedFile::literals`. A verbatim
          string has no fragment children, so the shared walk gains
          `LiteralGrammar::opaque` (its text between the quotes is one
          fragment) and `StringStyle::doubled_quotes` (`""` is one quote).
          Test: `tests/literals.rs` (parser and `search_literals`); the
          other languages' literal tests are unchanged. Corpus: no changes.
          Repository snapshot (with `init --force`): 0 -> 44 C# literals;
          other languages' literal rows identical; C# relations unchanged
          (764, no resolution changes); database file 39,493,632 bytes
          either side. Dead code 123 -> 123. C# feature score 60% -> 70%;
          area Search 70% -> 90%.
    - [x] C++ string literals: each string or raw (`R"(…)"`) string goes
          through the shared prose filter into `ParsedFile::literals`,
          escapes resolved unless raw; each piece of a concatenation is its
          own literal. Test: `tests/literals.rs` (parser and
          `search_literals`). Corpus: no changes. Repository snapshot (with
          `init --force`): 0 -> 48 C++ literals; other languages' literal
          rows identical; C++ relations unchanged (838, no resolution
          changes); database file 39,493,632 bytes either side. Dead code
          123 -> 123. C++ feature score 50% -> 60%; area Search 60% -> 80%.
    - [x] PHP string literals: each run of fixed text of a single-quoted,
          double-quoted, heredoc or nowdoc string, between `$x` / `{$…}`
          interpolations, goes through the shared prose filter into
          `ParsedFile::literals`; a heredoc's or nowdoc's body node is read
          as the string. The shared walk now resolves an escape node even
          in a raw-styled string (`raw` keeps only a fragment's
          backslashes), so a single-quoted `\'` reads `'` and `C:\data`
          stays. Test: `tests/literals.rs` (parser and `search_literals`);
          the other languages' literal tests are unchanged. Corpus: no
          changes. Repository snapshot (with `init --force`): 0 -> 68 PHP
          literals; other languages' literal rows identical; PHP relations
          unchanged (1184, no resolution changes); database file 39,493,632
          bytes either side. Dead code 123 -> 123. PHP feature score 65% ->
          75%; area Search 80% -> 100%.
    - [x] Lua string literals: each quoted or long (`[[…]]`) string goes
          through the shared prose filter into `ParsedFile::literals`;
          escapes (inside `string_content`) are resolved in a quoted string,
          a long string keeps its backslashes. Test: `tests/literals.rs`
          (parser and `search_literals`). Corpus: no changes. Repository
          snapshot (with `init --force`): 0 -> 54 Lua literals; other
          languages' literal rows identical; Lua relations unchanged (410,
          no resolution changes); database file 39,493,632 bytes either
          side. Dead code 123 -> 123. Lua feature score 60% -> 70%; area
          Search 60% -> 80%.
    - [x] Bash string literals: each run of fixed text of a `"…"` string,
          between `$x` / `${…}` / `$(…)` / `$((…))` expansions, and each
          `'…'` or `$'…'` string go through the shared prose filter into
          `ParsedFile::literals`. The shared walk's `opaque` kinds now take
          their closing quote as the delimiter (`'` as well as `"`), and
          `StringStyle::shell_escapes` keeps a backslash that is no shell
          escape (`"C:\data"`). Heredoc bodies are not read (grammar: their
          text before the first expansion is in no node; documented as a
          gap). Test: `tests/literals.rs` (parser and `search_literals`);
          the other languages' literal tests are unchanged. Corpus: no
          changes. Repository snapshot (with `init --force`): 0 -> 530 Bash
          literals; other languages' literal rows identical; Bash relations
          unchanged (1852, no resolution changes); database file 39,493,632
          bytes either side. Dead code 123 -> 123. Bash feature score 60% ->
          70%; area Search 80% -> 100%.
    - [x] PowerShell string literals: each run of fixed text of an
          expandable string or here-string (between `$x` / `$(…)` / `${…}`
          interpolations) and each verbatim string or here-string go
          through the prose filter into `ParsedFile::literals`. The grammar
          gives an expandable string no fragment nodes, so the crate reads
          the text between the interpolation children with its own walk
          (`src/literals.rs`) instead of the shared one; backtick escapes
          are resolved, a doubled quote is one quote, a backslash is text.
          Test: `tests/literals.rs` (parser and `search_literals`).
          Repository snapshot (with `init --force`): 0 -> 285 PowerShell
          literals; other languages' literal rows identical; PowerShell
          relations unchanged (830, no resolution changes); database file
          39,493,632 bytes either side. Dead code 123 -> 123. PowerShell
          feature score 50% -> 60%; area Search 60% -> 80%.
    - [x] JS/TS repeated code: `JsTsTokenSource` (`src/tokens.rs`) gives
          `mct-cli duplicates` the tokens of `.js`/`.jsx`/`.mjs`/`.cjs`/
          `.ts`/`.mts`/`.cts`/`.tsx` files, with the grammar the parser picks
          (`grammar_for`), and is registered in `build_token_sources`. Each
          function or method the parser indexes has a callable span that
          matches its symbol exactly: declarations, class and object
          methods, bodyless TS method signatures, `const f = () => …`,
          arrow-valued class fields, CommonJS member exports and export
          object pairs. A TypeScript `...rest` parameter keeps no parameter
          role (its wrapper's parent also holds the default value). Tests:
          `tests/duplicates.rs` (through the real index) and
          `tests/tokens.rs`. Repository snapshot, defaults (6 lines, 40
          tokens): candidates 7,464 -> 10,483, JS/TS now in
          `supported_languages`, 0 skipped (status complete), groups 147 ->
          147 (no JS/TS clone that large); at 2 lines / 12 tokens, 2 JS/TS
          groups. JS/TS feature score 90% -> 100%; area Quality 50% -> 100%.
    - [x] Go repeated code: `GoTokenSource` (`src/tokens.rs`) gives
          `mct-cli duplicates` the tokens of `.go` files and is registered
          in `build_token_sources`. Functions, methods and interface methods
          have callable spans matching their symbols; `var f = func…`, whose
          symbol spans the name only, gets a name-only span, so it is
          analyzed (one token, never grouped) instead of skipped. No body
          shape is reported: a Go `block` holds one `statement_list`, which
          the shared reader would count as one statement. Test:
          `tests/duplicates.rs` (through the real index; the func-value
          case fails without its span). Repository snapshot, defaults:
          candidates 10,483 -> 10,720, 0 skipped, groups 147 -> 148 (one Go
          group in the corpus `ledger/account.go`, SUSPICIOUS). Go feature
          score 80% -> 90%; area Quality 50% -> 100%.
    - [x] Java repeated code: `JavaTokenSource` (`src/tokens.rs`) gives
          `mct-cli duplicates` the tokens of `.java` files and is registered
          in `build_token_sources`. Methods and constructors (annotations
          included, as in the symbol) have callable spans matching their
          symbols; a record component, whose accessor the parser indexes
          over the component, gets the component's span, so it is analyzed
          (one line, never grouped) instead of skipped. Test:
          `tests/duplicates.rs` (through the real index; the record case
          fails without its span). Repository snapshot, defaults: candidates
          10,720 -> 11,019, 0 skipped, groups 148 -> 148 (no Java clone that
          large); at 2 lines / 12 tokens, 12 Java groups. Java feature score
          75% -> 85%; area Quality 25% -> 75%.
    - [x] Kotlin repeated code: `KotlinTokenSource` (`src/tokens.rs`)
          gives `mct-cli duplicates` the tokens of `.kt` files and is
          registered in `build_token_sources`. Every `fun` (member,
          top-level, local, extension, interface; annotations included, as
          in the symbol) has a callable span matching its symbol;
          `val f = { … }` / `val f = fun(…) …` outside a class body, whose
          `Function` symbol spans the whole `val`, gets that span (shared
          `named_lambda` check). The grammar parses `true`/`false`/`null` as
          identifiers, so they stay identifier tokens; no body shape is
          reported (a `function_body` holds one `block`). Test:
          `tests/duplicates.rs` (through the real index; the named-lambda
          cases fail without its span). Repository snapshot, defaults:
          candidates 11,019 -> 11,230, 0 skipped, groups 148 -> 148; at 2
          lines / 12 tokens, 4 groups with Kotlin members. Kotlin feature
          score 75% -> 85%; area Quality 50% -> 100%.
    - [x] C# repeated code: `CSharpTokenSource` (`src/tokens.rs`) gives
          `mct-cli duplicates` the tokens of `.cs` files and is registered
          in `build_token_sources`. Methods, constructors and local
          functions (attributes included, as in the symbol) have callable
          spans matching their symbols; a destructor (`~Cart`), an operator
          (`operator +`) and a conversion operator (`operator int`) get the
          name the parser gives them, and a local bound to a lambda gets
          its declarator's span, so none is skipped. Test:
          `tests/duplicates.rs` (through the real index; the operator,
          destructor and bound-lambda case fails without those spans).
          Repository snapshot, defaults: candidates 11,230 -> 11,440, 0
          skipped, groups 148 -> 148; at 2 lines / 12 tokens, 2 groups with
          C# members. C# feature score 70% -> 80%; area Quality 25% -> 75%.
    - [x] C++ repeated code: `CppTokenSource` (`src/tokens.rs`) gives
          `mct-cli duplicates` the tokens of C++ files and is registered in
          `build_token_sources`. Definitions (named by the last segment of
          `Cart::total`, or `operator==`, `~Cart`), prototypes outside a
          function body, a lambda bound to a name (its `init_declarator`)
          and a function-like macro have callable spans matching their
          symbols, so none is skipped. A macro now ends on its own last
          line (`directive_location`); its node runs through the line
          break, so a one-line `#define SQ(x) …` used to end a line late.
          Tests: `tests/duplicates.rs` (through the real index; two of the
          three fail without the spans) and `tests/macros.rs`
          (`a_macro_ends_on_its_last_line`). Repository snapshot
          (`init --force`), defaults: candidates 11,440 -> 11,677, 0
          skipped, groups 148 -> 149; at 2 lines / 12 tokens, 2 groups
          with C++ members. C++ feature score 60% -> 70%; area Quality
          25% -> 75%.
    - [x] PHP repeated code: `PhpTokenSource` (`src/tokens.rs`) gives
          `mct-cli duplicates` the tokens of `.php` files and is registered
          in `build_token_sources`. Functions and methods (attributes
          included, abstract and interface ones too) have callable spans
          matching their symbols, and a closure or arrow function assigned
          to a variable (`$cb = function () { … };`) gets the span of the
          closure under the variable's name, so none is skipped. The
          `<?php` tag and inline HTML are trivia. Test:
          `tests/duplicates.rs` (through the real index; the bound-closure
          case fails without that span). Repository snapshot, defaults:
          candidates 11,677 -> 11,946, 0 skipped, groups 149 -> 149; at 2
          lines / 12 tokens, 12 groups with PHP members (getters in the PHP
          corpus). PHP feature score 75% -> 85%; area Quality 50% -> 100%.
    - [x] Bash repeated code: `BashTokenSource` (`src/tokens.rs`) gives
          `mct-cli duplicates` the tokens of shell files and is registered
          in `build_token_sources`. Every function, in both forms
          (`function f` and `f()`), nested, redirected or with a subshell
          body, has a callable span matching its symbol, so none is
          skipped. A command's words are identifiers, as a call's callee
          is in other languages: the broad normalization compares the
          shape of commands and the consistent one tells commands apart.
          Test: `tests/duplicates.rs` (through the real index). Repository
          snapshot, defaults: candidates 11,946 -> 12,106, 0 skipped,
          groups 149 -> 149; at 2 lines / 12 tokens, no group with Bash
          members. Bash feature score 70% -> 80%; area Quality 50% -> 100%.
    - [x] PowerShell repeated code: `PowerShellTokenSource`
          (`src/tokens.rs`) gives `mct-cli duplicates` the tokens of
          PowerShell files and is registered in `build_token_sources`, so
          no code language is left in `unsupported_languages`. Functions,
          filters, nested functions, class methods and constructors have
          callable spans matching their symbols; none of these nodes has a
          `name` field, so every span comes from the callback. A command's
          name is an identifier, as in Bash. Tests: `tests/duplicates.rs`
          (through the real index, and the spans compared with the
          parser's symbols, which fails without the callback). Repository
          snapshot, defaults: candidates 12,106 -> 12,208, 0 skipped,
          groups 149 -> 149; at 2 lines / 12 tokens, 2 groups with
          PowerShell members (`Die` / `Stop-Usage` in `scripts/windows/`).
          PowerShell feature score 60% -> 70%; area Quality 50% -> 100%.
    - Measurement note: until 2026-11-13 a repository snapshot taken
          with `init` (no `--force`) kept the parse of unchanged files, so
          the C#, PowerShell and Kotlin entries above first reported no
          changes. They are re-measured; earlier entries were not.
    - [x] JS/TS module-level bindings: `const X = 1` is a `constant`,
          `let`/`var` a `variable` (exported or not, each name of
          `let a = 0, b`), with no parent and the declaration without its
          value as signature. A function value stays a `function`; a
          destructuring pattern and a `require(…)` binding (an import) declare
          nothing; nor does a binding inside a function or block. A bare call
          to such a binding targets this file, as one to a function does.
          Test: `tests/top_level_variables.rs`. Corpus: 295 -> 307 symbols.
          Repository snapshot (JS/TS, 24218 relations, 215 constants and 585
          variables added): 68 unresolved -> resolved (named imports such as
          `{ store } from "./core.js"` and same-file calls such as
          `badgeVariants(…)`); 1292 resolved -> ambiguous, of which 1255 are
          within one minified bundle (a top-level `var e` beside a nested
          `function e`), 22 bundle calls to a minifier-reused local that
          matched another bundle by name, and 15 named imports of a binding
          named like its file (`{ drafts } from "./drafts"`, now ambiguous
          with the module symbol it matched before); 57 unresolved ->
          ambiguous, 30 ambiguous -> resolved. Dead code 122 -> 122
          (constants and variables are not dead-code candidates).
    - [x] JS/TS call and import evidence: a bare call `f()` (and a
          same-file function used as a value) with no import or global
          evidence targets this file when nothing around it binds `f` and the
          file declares `f` outside any type, or when an enclosing local
          binds `f` and the file declares no `f` (the local has no symbol, so
          the call stays unresolved). Each ES import binding names the module
          its specifier ends in, as a call through it already did. Test:
          `tests/same_file_calls.rs`. Corpus unchanged. Repository snapshot
          (JS/TS, 24218 relations): 2219 ambiguous -> resolved, 329
          ambiguous -> unresolved, 73 resolved -> unresolved (calls to
          locals that matched another file's name, among them
          `const { duplicateBrief } = await ai()` whose name match was right
          by coincidence, with no evidence); none newly ambiguous or newly
          resolved from unresolved. Dead code 122 -> 122.
    - [x] TS constructor parameter properties: `constructor(private
          readonly store: Store, public size = 0, protected owner?: User)`
          gives a `field` of the class per parameter with an accessibility
          keyword or `readonly`, at the parameter, with its visibility and
          `readonly`; a plain parameter declares nothing. `this.f()` is now
          qualified by the class when its body declares `f` as a field or
          parameter property, as it already was for a method. Test:
          `tests/parameter_properties.rs`. Corpus: 275 -> 295 symbols.
          Repository snapshot (JS/TS, 24218 relations): 3 `this.now()` calls
          now resolve to their own class's field; 1 unresolved call
          (`Array.from` in a minified bundle that binds `Array`) and 2
          resolved bare calls (`to(e)` in `review-dist/review.js`) now also
          match a new corpus field by name, the existing name-only fallback
          for calls with no target (#395); 33 unresolved calls (mostly
          `performance.now()` and bare `now()`) become ambiguous the same
          way. Dead code 122 -> 122.
    - [x] JS/TS decorators: `@sealed`, `@ns.track` and `@Component({…})`
          give `calls` from the decorated class, field or method (a
          parameter's from its method), since the runtime calls the
          decorator with what it decorates. TypeScript puts a method's
          decorators before it in the class body and JavaScript inside it;
          both are the method's. The callee helpers are shared with
          `call_expression`. Test: `tests/decorators.rs`. Corpus and
          repository snapshot unchanged (no decorator): JS/TS relations
          24218, dead code 122.
    - [x] Kotlin file-level declarations: `typealias` is a `type_alias`,
          `const val` a `constant`, any other `val`/`var` a `variable` (each
          name of `val (a, b) = …` too), all with no parent; an extension
          property `val T.p` is a `field` of `T`, as an extension `fun` is a
          method of `T`. Test: `tests/top_level_declarations.rs`. Corpus:
          symbols 484 → 488 (`Handler`, `Rate`, `NO_DISCOUNT`,
          `Money::isPositive`). Repository snapshot: the same 4 Kotlin
          symbols, relations unchanged at 806, dead code at 122.
    - [x] C++ `#define`: an object-like macro is a `constant` and a
          function-like one a `function` (as Rust's `macro_rules!`), with no
          parent, since the preprocessor knows no namespace or class. An
          include guard (`#ifndef X` then `#define X` with no value) is no
          symbol. Test: `tests/macros.rs`. Corpus unchanged (no macro).
          Repository snapshot: C++ constants 16 → 17 (`CONFIG` in the
          depgraph fixture), relations unchanged at 542, dead code at 122.
    - [x] Kotlin qualified supertypes: `class C : store.Basket<T>()` and
          `: store.Sized` gave `extends`/`implements store` (the package),
          and an `override` looked for the member in `store`. Every
          supertype now takes the type's last segment, as the constructor
          call already did. The repository snapshot has no qualified
          supertype: Kotlin relations unchanged at 806, dead code at 122.
    - [x] C++ mem-initializers: one that names a base of the class
          (`B() : A(1)`, `ns::A<int>{2}`) gives `calls A` from the
          constructor, and one that names the class itself (a delegating
          constructor) gives `calls B`, both restricted to a constructor
          declared in that class; `std::` bases are external. The bases come
          from the class definition in the same file, so an out-of-line
          constructor of a class defined in another file still gives none
          (checklist line stays `[~]`). Corpus snapshot: 4 new relations.
          Repository snapshot: C++ relations 538 → 542 (2 resolved to
          `StorageError::StorageError`, 1 ambiguous between two `Product`
          constructors, 1 `std::runtime_error` unresolved because the file
          opens `namespace std`); dead code unchanged at 122.
    - [x] Kotlin `: Base(4)` in a class or object header and
          `constructor(…) : super(…)` give `calls Base` from the class (a
          Kotlin constructor is no symbol), restricted to a class; `super(…)`
          only when the header names one supertype without `()`, and to
          `Any`, external, when it names none. `this(…)` gives nothing (the
          class calling itself). On the snapshot: 14 new Kotlin relations
          (10 resolved to sealed-class parents, 4 unresolved stdlib
          exceptions); dead code unchanged at 122.
    - [x] C# `: this(…)` and `: base(…)` give `calls`, restricted to a
          constructor declared in the enclosing type or in the base list's
          first entry (an interface there has none, so nothing matches);
          `: base()` with no base list (`object`) is external. On the
          snapshot: 18 new C# relations (12 resolved, 5 ambiguous between
          overloaded constructors, `Exception` unresolved); dead code
          unchanged at 122.
    - [x] Java `this(…)` and `super(…)` give `calls`, restricted to a
          constructor (a `method`) declared in the enclosing class or in
          the class `extends` names; `super()` with no `extends`
          (`Object`) or on a JDK-imported superclass is external. On the
          snapshot: 9 new Java relations (`Orders` → `Jdbc.Jdbc`
          resolved; 8 `java.lang` exceptions unresolved, since an
          unimported `java.lang` name is not proven external); dead code
          unchanged at 122.
    - [x] JS/TS `super(…)` gives `calls Base` for the base a class
          declaration names, with the same global and import evidence as
          `new Base()`. On the snapshot: 7 new JS/TS relations (6 `Error`
          external, `Observable` resolved); dead code unchanged at 122.
    - [x] Java and Kotlin annotations: `@Audited` on a declaration gives
          `references Audited` from the annotated symbol, restricted to an
          annotation type (Java `interface`, Kotlin `class`), as C#
          attributes already did. On the snapshot: Java relations 891 →
          959 (14 resolved, 54 unresolved, 43 of them `@Override`, which
          nothing in the repository declares), Kotlin 789 → 792
          (3 unresolved). Dead code unchanged at 122.
    - [x] Kotlin: `@X annotation class D` and `@X enum class E { A }` at
          file level had no symbol, because tree-sitter-kotlin-ng 1.1.0
          parses them as an annotated infix expression without a syntax
          error. The parser reparses with those annotations blanked (same
          offsets), so the class is indexed; its own annotations give no
          relation. Corpus: `PricingDsl` indexed (symbols 483 → 484).
          Snapshot: both `@PricingDsl` references unresolved → resolved;
          dead code unchanged at 122.
    - [x] C++ `new T(…)`, `new T`, `new ns::T{}` and `new T<U>(…)` give
          `calls T`, as `T()` does; `new std::T` is external and
          `new int[4]` gives nothing. No change on the snapshot (538 C++
          relations before and after; dead code 122).
    - [x] Kotlin supertypes: `interface B : A` gives `extends` (it gave
          `implements`) restricted to an `interface`, and `: Base(4)`
          targets a `class`, so a factory function `fun Base()` is not a
          candidate. A class's bare supertype keeps `implements` with no
          kind, since it can be the superclass when only secondary
          constructors call `super(…)`. No change on the snapshot (27
          Kotlin supertype relations before and after; none from an
          interface).
    - [x] PowerShell: an assignment inside a `class` body (`$this.Radius = $r`,
          a method's `$diff = …`) and a member or element assignment
          (`$cfg.Name = …`, `$list[0] = …`) no longer add a script
          `variable`. Corpus: symbols 87 → 82, all five removed ones inside
          class methods; relations unchanged at 261.
    - [x] Java supertypes: `interface B extends A` gives an `extends`
          relation, and every supertype relation targets a type (`class` for
          a class's `extends`, `interface` otherwise), so a same-named
          constructor or method is no longer a candidate. On the snapshot:
          relations 890 → 891, `Repository.java:224 Jdbc` ambiguous →
          resolved to the class, dead code unchanged at 122. Python, Go,
          Java and Rust cells re-probed; the others are still to do.
    - [x] Python manifests: `pyproject.toml` (PEP 621 `dependencies` and
          `optional-dependencies`, PEP 735 `dependency-groups`, Poetry's
          `dependencies`, `group.<name>.dependencies` and `dev-dependencies`
          without `python`) and Pipenv's `Pipfile` (`packages`,
          `dev-packages`) are read into `dependencies`, next to
          `requirements.txt`. A PEP 508 direct reference (`name @ url`) is the
          name with no version, in `requirements.txt` too; `*` is no
          constraint; `[build-system] requires` is not a dependency. Tests:
          `manifests::tests` (`pyproject_toml_…`, `pipfile_…`,
          `requirements_txt_reads_a_direct_reference_by_its_name`) and
          `tests/manifests.rs`
          `pyproject_toml_dependencies_appear_in_status_under_python`. This
          repository has no `pyproject.toml` or `Pipfile`, so its index and
          dependency counts are unchanged.
- [x] Inherited methods, using supertype data (#479, ADR-037).
      A type-qualified relation also has as candidate a method of an
      ancestor the index records for that type (`extends`/`implements`
      relations, same language, up to 8 levels); the nearest level that
      declares a member of that name wins, the type's own members first. A
      `target_module` then pins the qualifier type, not the ancestor (PHP
      `$this->log()` reaches a trait of another namespace). Migration 18, no
      reparse. On this repository: 48 relations unresolved → resolved (C# 20,
      PHP 22, Java 4, TS 1), each to the declaring ancestor's method (6 of
      them two or three levels up), and 1 unresolved → ambiguous (a PHP
      trait conflict settled by `insteadof`, which is not modelled); nothing
      else changes state, dead code unchanged. Tests: `schema.rs`
      (`inherited_member_migration_…`), `mct-index/tests/relation_resolution.rs`,
      `mct-lang-php/tests/inherited_members.rs`.
- [~] Members of an anonymous class or an enum constant's body are recorded
      under the enclosing type (Java, Kotlin), which leaves their overrides
      ambiguous (see D8).
  - [x] Enum constant bodies: a method of `NEW { … }` (Java) or of an enum
        entry's body (Kotlin) has the constant as its parent, the way javac
        compiles each body to its own subclass. The constant is a field of
        the enum, and the enum stays the body's supertype. On this
        repository: Java overrides 14 → 2 ambiguous and 14 → 26 resolved,
        Kotlin 5 → 4 ambiguous and 28 → 29 resolved, each new resolution to
        the enum's abstract or open method. Relation and symbol counts and
        dead code are unchanged.
  - [ ] Anonymous classes (`new Listener() { … }`, `object : T { … }`). They
        have no name in the source, so a parent for their members is a
        naming decision (javac's `Outer$1`, the enclosing method, or no
        parent). Waiting for that decision.
- [x] Kotlin: the grammar reports a syntax error for a one-line body whose
      last member has no terminator (`interface Shape { fun area(): Double }`,
      `ADD { override fun apply() = 1 };`). The parser now reparses
      incrementally with a `;` in the blank before each such `}`, at the same
      offsets, and keeps only a clean tree; a real syntax error is still
      rejected (`tests/one_line_bodies.rs`). This repository's 14 Kotlin files
      were already clean, so its index is unchanged. Each reparse pass costs
      one parse, and a 12 KB file of 400 one-line classes takes 32 ms against
      3 ms for its multi-line spelling (release build, 20 runs).
- [x] C++ supertypes: `struct Mid : public Base` was ambiguous between the
      class `Base` and its constructor `Base(int)`. Decided by the
      maintainer (#388, ADR-039): instead of a multi-kind `RelationTarget`,
      migration 22 adds a view predicate. A C# or C++ `extends`/`implements`
      relation has no `method`, `function`, `field`, `variable` or `constant`
      candidate. Test:
      `schema::tests::supertype_migration_drops_non_type_candidates_in_csharp_and_cpp`.
      Repository snapshot: C++ extends 4 ambiguous + 1 resolved -> 5
      resolved; C# 30 resolved before and after.
- [ ] C++: a member declared in the class and defined out of line
      (`Product::describe`) is two symbols, so a relation to it, an
      `overrides` or a qualified call, has two candidates and stays
      ambiguous. Merging the pair is a resolution change for every C++
      relation (see D8).
- [x] Docs: PHP (`composer.json`) and Lua (`.rockspec`) already list their
      declared dependencies in `get_indexing_status`; the checklists said
      `[ ]`. Probed with the real binary (`init --force` then `status`):
      `monolog/monolog ^3.0` and `lpeg ~> 1.0`, the `php` and `lua` platform
      entries skipped. Scores: PHP and Lua features 65→75 / 60→70, structure
      50→83. No code change.
- [x] Kotlin: a local `fun` has the function or method it is declared in
      as `parent` (it stays a `function`; a member keeps its type). Corpus:
      5 symbols renamed (`packingSlip::rule`, `recomputeReorderPoint::stdDev`…),
      none added or removed. Tests updated on purpose: `corpus.rs` and
      `parse.rs` pinned "no parent", `overrides.rs` rendered the anonymous
      `object : Runnable`'s `run` with an empty parent (now `start`).
      Kotlin constructors, companion objects and anonymous classes stay as
      decided (see the `[!]` items).
- [x] C#: `get_indexing_status` lists the `PackageReference` items of a
      `.csproj` (version from the attribute or a `<Version>` element; none
      for a central-package reference; commented-out items skipped).
      `Directory.Packages.props` and `packages.config` are not read.
      Scores: C# features 55→65, structure 67→100. Java (`pom.xml`),
      Kotlin (Gradle DSL) and C++ (`CMakeLists.txt`) stay out: no single
      stable format, as `manifests.rs` already says.
- [x] Java: a field initializer is walked like an initializer block, so
      the calls and anonymous classes in `Runnable r = new Runnable() { … };`
      are indexed. Corpus: +16 calls (`new HashMap<>()`,
      `Logger.getLogger(…)`), symbols unchanged; this repository: the same
      16 Java calls, dead code unchanged.
- [x] Relations: inheritance, implementations and overrides (3.3, depends on
      D8). Audited with one sample per language (a base class or trait, an
      interface, and a subclass overriding a method), indexed with
      `init --force`, listing the `extends`, `implements` and `overrides`
      relations. What each parser emits, by design (D8: explicit evidence
      only, never a shared name):
  - `extends` and `implements`: Java, Kotlin, C#, PHP, C++ (both bases as
    `extends`), TS (class and `implements`), Python (`extends`), Lua
    (`extends` from `setmetatable(… { __index = Base })`), Go (`extends`
    from an embedded struct), Rust (`implements` from `impl Trait for T`).
  - `overrides`: Java `@Override`, Kotlin and C# `override`, C++
    `override`, Rust trait impl methods. Python `@override`, PHP
    `#[\Override]` and a TS `override` modifier give it only when written,
    so the samples without those markers have none.
  - Not emitted, on purpose: an implicit interface implementation (C#
    `public int Area()`, Java without `@Override`, a Go struct satisfying an
    interface) and an overriding method with no marker. Naming it would be a
    shared-name match, which D8 rules out.
  - Result: no language is missing a relation its syntax states.
- [x] Language-specific features (3.4), each checked against the real
      grammar. For every code language the grammar crate's
      `node-types.json` was compared with the node kinds the parser
      handles, then each unhandled kind that can declare a symbol or name
      a use was probed in a scratch project with `init --force` and
      `find_dead_code`. Java, Kotlin, C#, Go, PHP, Lua, Python, Rust, C++,
      TS/JS, Bash, PowerShell and CSS are done. Findings, each with its
      own PR: Java record compact constructor (#518), `module-info.java`
      (#519), Rust `macro_rules!` bodies (#520), Java method references
      and enum constant arguments (#526), PHP closure variables (#527),
      C# `nameof` (#528), JS/TS classes and enums used as values (#525).
      Bash, PowerShell and CSS had none: Bash and PowerShell handle every
      declaring kind; CSS indexes rules only, by design (the table above
      puts CSS out of scope for declarations). HTML, Markdown, XML and
      XAML have no declarations.
- [~] Positive and negative fixtures for each language (3.5).
  - [x] Survey, not a review: every language crate has a corpus directory
        of 8-10 fixture files and tests that assert an absence. A grep
        for negative-looking assertions (`assert!(!…)`, `is_empty()`,
        `None`, `false`, names such as `unexpected` or `never`) counts
        18-96 per crate against 25-162 tests (lowest ratios: PowerShell
        21/47, C# 29/57, HTML 16/32, Kotlin 38/80). The count shows no
        language without negatives; it does not show that each rule has
        one. The box stays `[~]` until a fixture-by-fixture review, which
        needs a scope from the maintainer.

## Block 4: quality, fixtures and performance

- [x] Index pollution from `duplicate-app`, `omni-app`, `portfolio-3d-app`
      and other fixture projects.
  - [x] Rust: an imported crate's item is never resolved to a same-named
        fixture item (`crates/mct-eval` `#[derive(Serialize)]` →
        `mct-lang-rust/tests/fixtures/depgraph/src/other.rs`); see D6.
  - [x] Production relations whose only candidate is in a fixture, in the
        other languages. Most were a function local to another function
        (JS/TS `matchMedia` → a `const` inside `tests/dashboard/harness.mjs`'s
        setup, `vi` → a nested function of the minified `notes-dist/notes.js`).
        Decided by the maintainer (#376, ADR-040): migration 23 adds a view
        predicate, so a function that a function or method of its own file
        encloses (by stored span) is no candidate from another file. Test:
        `schema::tests::nested_function_migration_scopes_candidates_to_their_file`.
        Repository snapshot: 2,923 relations lose candidates; 118 ambiguous
        -> resolved, 112 false resolutions -> unresolved.
- [x] Path filter with a trailing slash. A scope path is normalized once in
      `mct-index` (`queries::scope_path`): `src/`, `./src`, `./src/` and
      `src//` are `src`, and `.`/`./` is the whole project. Before, any of
      them matched nothing (`LIKE 'src//%'`) in `find_symbol`,
      `find_references`/`find_calls`/`find_callers`, `list_symbols`,
      `get_project_overview` and `find_dead_code`; `find_duplicate_code`
      only trimmed the trailing slash.
- [x] Inline module resolution.
  - [x] Rust: an item declared in an inline `mod m { … }` (function,
        struct, enum, trait, type, const, static, macro, nested `mod`) has
        `m` as its parent, as a C++ namespace member does, so `m::f()`,
        `m::Type` and `m::n::f()` match it through the `module = m`
        evidence the path already carries. No schema change. Against
        `main` on this repository's snapshot: Rust relations and symbols
        unchanged (96923, 59013), 658 symbols gain a parent (mostly
        `#[cfg(test)] mod tests` functions), 3 relations unresolved →
        resolved, each to the right item (`inner::delegate()` in the
        dead-code fixture no longer stays unresolved, `dimensions::Size`
        and `dimensions::stacked_volume` in the corpus), nothing else
        changes state, dead code unchanged at 123. In the dead-code
        fixture the outer `delegate`, which nothing calls, is now a
        candidate: the call no longer counts for it by name. Tests:
        `mct-lang-rust/tests/inline_modules.rs`, `dead_code.rs`. A path
        whose modules are all inline in the calling file also names that
        file as its target, so another file's same-named `mod` (or an
        `impl From<Id> for u64` under a local `mod u64`) is not a
        candidate (`primitive_conversions.rs`).
  - [x] `m::Type::f()`: the method's parent is the type, so the module
        evidence found no candidate. The `relation_candidates` view now also
        accepts a method whose parent type is declared in that module
        (migration, issue #478); `target_path` still pins the file, so
        another file's same-named `inner::Thing::make` is no candidate.
        Test: `mct-lang-rust/tests/inline_modules.rs`
        `a_method_reached_through_an_inline_module_and_its_type_resolves`
        (unresolved with 0 candidates before, resolved with 1 after).
- [x] Reading long functions through the context tools.
  - [x] `build_context_pack` caps a body at 200 lines (`source_lines`), and
        its footer said "raise `source_lines`" even at that cap. For a body
        past the cap the footer now names the hidden range (`… 60 more
        line(s), L201-L260: … read them from the file`), and while
        `source_lines` is below 200 it says how far raising it can go. On
        this repository, `mct-lang-rust` `visit_node` (L291-L827) ends with
        `L491-L827`. Test: `context_pack.rs`
        `a_body_longer_than_the_source_lines_cap_names_the_lines_to_read`.
  - [x] Paging past the cap through the tool itself: an optional
        `source_offset` (lines of each definition to skip, default 0;
        additive, issue #371). The page starts at that line, the doc comment
        shows on the first page only, and a body past the cap ends with
        `pass \`source_offset: N\` for the rest`. On this repository,
        `mct-lang-rust` `visit_node` (L296-L849, measured with the
        built `mct-cli`): offset 0 shows L296-L495, `source_offset: 200`
        L496-L695, `400` L696-L849 with no footer. Test: `context_pack.rs`
        `source_offset_pages_past_the_source_lines_cap`; the capped-footer
        test now expects the new wording.
- [~] False positives in impact analysis and dead code (D7 #331 covers part
      of this).
  - [x] Python: a function or class passed by name as an argument
        (`safely(score_verdicts, …)`, `sorted(rows, key=rank)`,
        `isinstance(exc, NotFoundError)`) is a `references` relation, recorded
        only with the evidence a bare call to the name gets (this file's
        `def`/`class`, an import, a builtin); a parameter or local records
        nothing. This repository: 165 new Python relations, 123 external
        (builtins such as `str`, `int`, `list`), 24 resolved, all to the
        right definition (`urls.py`'s `checkout` → `views.py`, not
        `LendingService.checkout`), and 18 unresolved (imported constants
        and stdlib classes, which have no indexed candidate). Dead code
        124 → 122 (`score_verdicts`, `score_subgroups`). Test:
        `mct-lang-python/tests/function_values.rs`.
  - [x] Python, the other value positions: an element of a tuple, list,
        set or dict value (`isinstance(e, (A, B))`, `{"k": rank}`), the right
        side of an assignment (`model = BookRecord`, `handler = rank`) and a
        returned name (`return wrapper`), with the same evidence rule. This
        repository: 44 new Python relations, 27 resolved (all to the right
        definition: Django `model = BookRecord` → `lending/models.py`,
        `return register` → its nested `def`), 11 external, 4 ambiguous (two
        decorators of `library/errors.py` each return a nested `wrapper`, and
        `path=` evidence can't tell the two apart), 2 unresolved. Dead code
        unchanged (122).
  - [x] Python, caught exceptions: the type in an `except` clause
        (`except NotFound`, `except (Timeout, Retry) as e`) is a
        `references` relation from the enclosing symbol, with the same
        evidence rule; a bare `except` and a parameter or local record
        nothing. Tests: `tests/except_clauses.rs`; Python corpus snapshot
        +14 references (2208 -> 2222 relations), reviewed.
  - [x] Python cffi: a function decorated `@ffi.def_extern()` gets a
        possible entry point note (ADR-027, rule `def-extern-callback`, no
        manifest requirement), since C code calls it through an
        `extern "Python"` declaration. `@ffi.callback(…)` and a bare local
        `@def_extern` get none. Tests: `libraries/cffi`,
        `tests/possible_entry_points.rs` (end to end through
        `scan_dead_code`).
  - [x] Python bound-method callbacks: `self.on_save` in a value position
        (`clicked.connect(self.on_save)`, `command=self.on_go`) is a
        `references` relation qualified by the enclosing class, only when
        that class body defines the method; an inherited method, a field
        and another object's attribute record nothing. A `@property` read
        in a value position counts as a use. Tests: `tests/bound_methods.rs`,
        `property_accessors.rs` (+1), the PySide6/CustomTkinter/Kivy/Dear
        PyGui library modules; Python corpus snapshot +1 reference
        (`Book::matches -> byline`).
- [x] Java, `module-info.java` (grammar check, 3.4): `module a.b { … }` is a
      `module` symbol spanning the file and each `requires` is an import of
      that module, external for `java.*`/`jdk.*`. End to end: two
      `module-info.java` in one repository, `requires com.example.core`
      resolves to the other file's declaration and `java.sql` is external.
      `exports`/`opens` name packages and record nothing. Stacked on #497.
  - [x] Kotlin: a type named in a property, parameter, return or receiver
        type, local, generic argument, cast or `is` check is a `references`
        relation (last segment of a qualified name), so a class or interface
        used only as a type is not dead code. Before, Kotlin recorded types
        only for supertypes and annotations. A type parameter, a supertype
        and an annotation add nothing more; the 14 core types (`String`,
        `Int`, `Unit`, `Any`…) are not recorded, since a repository does not
        declare them (this kept 265 of 758 candidate relations out).
        Corpus: +493 relations (835 → 1328, 214 name-matched across files
        from 113), symbols unchanged. Dead code over the corpus project:
        29 → 21 (`Request`, `Handler`, `Rate`, `Scope`, `CycleCount`,
        `StockTransfer`, `State`, `VatCategory` were false positives).
        Probe: 9 → 2. `X::class` is not covered here (it is the callable
        reference of #504). Tests updated on purpose: `annotations.rs`
        keeps only the references that carry the annotation kind;
        `index_integration.rs` counted every `LineItem` reference as a
        construction, now counts the calls and checks a type use exists.
        Test: `mct-lang-kotlin/tests/type_references.rs`.
  - [x] Rust: a type named in the turbofish of a call (`size_of::<Turbo>()`,
        `o.is::<Marker>()`, `"1".parse::<Item>()`) is a `references`
        relation from the function that writes it, so a type used only that
        way is not dead code (`Vec::<Gen>::new()` already was). The `_` of
        `collect::<Vec<_>>()` is no type and is not recorded; that also drops
        3 existing `references … -> _` rows. Corpus: +1 relation (`Vec`),
        −3 (`_`), symbols unchanged. This repository (494 Rust files, 38282
        symbols): dead code 1 → 1, symbols unchanged. Probe: `Marker` and
        `Turbo` were listed before. Test:
        `mct-lang-rust/tests/turbofish_types.rs`.
  - [x] PHP: a function named by a string argument of a function that takes
        a callable (`array_map('shout', $xs)`, `usort($xs, "by_name")`,
        `register_shutdown_function('on_exit')`; 20 such PHP functions) is a
        `references` relation, so the callback is not dead code. Only a
        function declared in the same file counts; a namespaced string
        (`'App\\shout'`), a method callable (`[$obj, 'm']`) and any other
        string record nothing. Corpus: no change (it has no string
        callable). Probe on a tiny tree: dead code listed `shout` before.
        `php` is not installed here, so the PHP semantics are not run.
        Test: `mct-lang-php/tests/string_callables.rs`.
- [x] Python, annotations: a name in a parameter, return or variable
      annotation (`h: Handler`, `-> Out`, `rows: list[Row]`, `x: A | None`)
      is a `references` relation with the evidence a bare call gets. A
      dotted name and a string forward reference are left alone. Probe:
      3 classes used only in annotations were dead code, now 0; the corpus
      snapshot grows by 706 lines, mostly external builtins (`int`, `str`).
- [x] Java, record compact constructor (found by comparing the grammar's
      declaration node kinds with the ones the parser names, 3.4): a
      `public Point { … }` is a `method` named after its record, and the
      calls of its body belong to it, not to the enclosing class or file
      module. Corpus: 4 new symbols, 11 calls change owner
      (`OrderService`, `Money`, `Order` -> the compact constructors),
      relations unchanged.
- [x] Rust, `macro_rules!` body (grammar check, 3.4): the transcriber of a
      rule (`helper($x) * 2`, `util::run($x)`) is walked with the macro as
      owner, so a function it names is used and is no longer reported as
      dead code; the matcher side and a metavariable named like a function
      record nothing. Probe: `helper`, called only inside a macro, was dead
      code, now it is not. Corpus: 1 new relation
      (`bounded -> InventoryError::Validation`).
- [x] C++, casts and alias targets: the type in `static_cast<T*>`,
      `dynamic_cast`, `reinterpret_cast`, `const_cast`, a C-style
      `(T*)p` cast and the target of `using Name = T;` is a `references`
      relation with the evidence a declared type gets (this file's type is
      pinned, `std::` is external, built-ins and template parameters give
      none). Stacked on #441. Corpus: 809 -> 823 relations, all `std::`
      or same-file types.
- [x] C++, template arguments: a type written as a template argument
      (`Box<Tag>`, `std::vector<std::pair<Row, int>>`, nested to any depth)
      is a `references` relation with the evidence a declared type gets.
      `type_uses.rs` now also expects `std::mutex` in
      `std::lock_guard<std::mutex>` (on purpose). Stacked on #516. Corpus:
      823 -> 852 relations.
  - [x] Java: a type named in a field, parameter, return type, `throws`,
        local, generic argument, cast, `instanceof` or class literal
        (`Kind.class`) is a `references` relation, so a class or interface
        used only as a type is not dead code. Before, Java recorded types
        only for `extends`, `implements` and annotations. A type parameter,
        the type of `new` (already a call), a supertype and a qualifier of a
        scoped name add nothing; a single-type JDK import is external.
        Corpus: +611 relations (1055 → 1666, 255 name-matched across files
        from 149), symbols unchanged; 90 of them are `String`, with no
        candidate. Dead code over the corpus project: 7 → 2 (`PriceList`,
        `RateSourceException`, `RoundingPolicy`, `State`, `RowMapper` were
        false positives; `Range` and `InMemory` remain). Probe: 8 → 1.
        `annotations.rs` updated on purpose: its helper collected every
        `references`, now it keeps only those that carry the annotation kind.
        Test: `mct-lang-java/tests/type_references.rs`.
- [x] JS/TS, `instanceof`: the class on the right of `x instanceof Marker`
      (also `ns.Marker`, by its last name) is a `references` relation. A
      parameter shadowing the name records nothing. Probe: a class tested
      only by `instanceof` was dead code, now it is not; the corpus gains 4
      relations (`ApiError`).
  - [x] Kotlin: a callable reference (`::parse`, `Box::size`, `tokens::get`)
        is a `references` relation to the function it names, so a function
        used only that way is not dead code. `Type::name` is qualified by
        `Type`; a bound `value::name` is a member name only; `Type::class`
        names no function. Corpus: +20 references (`::println`, `::get`,
        `Scope::parse`, `::describe`…), symbols unchanged. One is
        name-matched to the wrong candidate: `::describe` in
        `WarehouseApp.kt` (the top-level `describe(event)` of `Order.kt`)
        lands on `Inventory.describe()`, the same name-only choice a bare
        `describe(e)` call gets today. Probe on a tiny tree: dead code
        listed `parse` and `twice` before. Test:
        `mct-lang-kotlin/tests/callable_references.rs`.
- [x] Kotlin, class literal: `Box::class` is a `references` relation to
      `Box` (an uppercase simple name; `value::class` records nothing).
      Probe: a class used only as `Used::class` is no longer dead code, an
      unused one still is. Stacked on #504.
  - [x] C#: a type named in a field, property, parameter, return type,
        local, generic argument, cast, `is`/`as` check, `typeof`, `catch`,
        pattern or `foreach` is a `references` relation from the member that
        names it (last segment of a qualified name), so a class or interface
        used only as a type is not dead code. Before, C# recorded types only
        for base types. A type parameter, the type of `new` (already a call)
        and a base type add nothing; `int`/`string` are keywords, not
        identifiers. An `x is MAX` constant pattern is a reference to `MAX`
        too. Corpus: +424 relations (679 → 1103, 239 name-matched across
        files from 156), symbols unchanged; BCL names (`Task`,
        `CancellationToken`, `IEnumerable`) have no candidate. Dead code over
        the corpus project: 20 → 10 (`ErrorCode`, `Severity`, `Result`,
        `Unit`, `OrderStatus`, `StockChanged`, `Projection`, `Palette`,
        `ChangeKind`, `ServiceHost` were false positives). Probe: 8
        candidates → 0. Test: `mct-lang-csharp/tests/type_references.rs`.
  - [x] C++: a function of this file passed by name as a call argument
        (`std::transform(first, last, out, dbl)`, `std::sort(…, less)`) is a
        `references` relation, so the callback is not dead code. A parameter
        of an enclosing function with the same name shadows it; a variable
        and an unknown name record nothing. Known gap: a local variable named
        like a file function still counts. Corpus: no change (it passes no
        function by name). Probe on a tiny tree: dead code listed `dbl`
        before. Test: `mct-lang-cpp/tests/function_values.rs`.
  - [x] Bash: `trap handler SIGNAL` calls `handler` when the handler is a
        single plain word (`trap cleanup EXIT`, `trap 'on_err' ERR`), so a
        trap handler is not dead code. A command string (`trap 'echo bye;
        exit' EXIT`), `-`, `''`, `-p`/`-l` and an expansion name nothing.
        Corpus: +1 call (`trap run_cleanup EXIT` in `lib/log.sh`), symbols
        unchanged. Probe on a tiny tree: dead code listed `cleanup` before.
        Test: `mct-lang-bash/tests/trap_handlers.rs`.
- [x] C#, `static Main`: a class or struct declaring `static ... Main(...)`
      carries an entry-point hint (`dotnet`, `static-main`), as a framework
      convention does. It stays a dead-code candidate, since a project can
      name another entry point, and `find_dead_code` shows
      `possible_entry_point` next to it. An instance `Main`, `main` and a
      class without one carry no hint. Probe: `Program` was listed with no
      note, now it carries one.
- [x] Python, `__all__`: each string of a module-level `__all__ = [...]`
      (or `+=`, list or tuple) that names a `def` or `class` of the file is
      a `references` relation from the module, pinned to the file, so a
      function that is only re-exported is not dead code. A name defined
      elsewhere, a list built by a call and an `__all__` inside a function
      record nothing. Probe: an exported-only function was dead code, now it
      is not; this repository has no `__all__`, so no measurement on real
      code.
  - [x] Go: a function of this file used by name as a call argument
        (`http.HandleFunc("/", handler)`, `apply(helper)`) or as an element
        of a composite literal (`map[string]func(int) int{"h": helper}`) is a
        `references` relation, so the callback is not dead code. A parameter
        or a local (`:=`, `var`, `range`) of an enclosing function with the
        same name shadows it; a variable and an unknown name record nothing.
        Only functions of the same file count: a function declared in
        another file of the package is not referenced from here. Corpus: no
        change. Probe on a tiny tree: dead code listed `handler` and
        `helper` before. `go` is not installed here, so the Go semantics
        are not run. Test: `mct-lang-go/tests/function_arguments.rs`.
  - [x] Probed and already fine: Java (`this::inst`, `A::parse`, `A::new`),
        C# (`d.Changed += OnChanged`, `Func<int,int> f = Twice`,
        `new Func<int,int>(Twice)`) and Rust (`.map(parse)`,
        `.map(Self::helper)`, `let f: fn(i32) -> i32 = double`): none is
        listed as dead code.
  - [x] Lua: a function of this file used by name as a call argument
        (`table.sort(t, cmp)`) or a table field value (`{ on = handler }`)
        is a `references` relation, so the callback is not dead code; a
        parameter that shadows it, a variable or an unknown name records
        nothing. Corpus: +4 relations (`compare_locations`, `tick`, `cors`,
        `require_tenant`, all callbacks); symbols unchanged. Probe on a tiny
        tree: dead code listed `cmp` and `handler` before. Test:
        `mct-lang-lua/tests/function_values.rs`. The same probe shows the
        same false positives for Kotlin (`::parse`), PHP (`'shout'` string
        callable), C++ (`std::transform(…, dbl)`) and Bash (`trap cleanup
        EXIT`); Java method references and C# method groups were fine.
- [x] Lua, function returned or assigned by name: `return handler`,
      `alias = handler`, `local alias = handler` and `M.slot = handler` are
      `references` relations, with the same scope rule as an argument (a
      parameter that shadows the function records nothing). Probe: a
      function returned from another function was dead code, now it is not.
      Corpus: 4 new relations. Stacked on #502.
  - [x] Rust: a match guard (`None if text.is_some_and(is_final)`) is an
        expression, not part of the arm's pattern, so its names are uses.
        Before, `is_final` was taken for a local of the whole function and
        its value use was dropped. This repository's snapshot: dead code
        123 → 122 (`mct-lang-python`'s `is_final`). Test:
        `a_match_guard_uses_a_function_its_pattern_does_not_bind` in
        `mct-lang-rust/tests/parse.rs`.
  - [x] Next.js App Router: the exports it loads by file name (`page` and
        `layout` default exports, `route` handlers, `generateStaticParams`,
        `generateMetadata`) stay candidates and carry a possible-entry-point
        note when `<root>/package.json` declares `next` 13 or later
        (ADR-027). This repository's snapshot: 10 of the 12 `website/`
        candidates get the note; the count is unchanged by design. Tests:
        `mct-lang-js-ts/tests/nextjs.rs`, `dead_code.rs`.
  - [x] Object-literal methods called by a library (`tokenizer(src) {…}`, a
        `MarkedExtension`): a `method_definition` inside an object literal
        carries a "possible entry point" hint (`javascript`,
        `object-literal-callback`; option 2 of issue #475, no schema
        change, no rule by name). It stays a candidate, so the count is
        unchanged. This repository: 121 candidates before and after, 2 of
        them with the note (`tokenizer` in `notes-dist/notes.js` and one
        `[Symbol.iterator]` of `graph-dist/graph.js`). Test:
        `mct-lang-js-ts/tests/object_literal_callbacks.rs`.
  - [ ] A renamed default import (`import SearchDialog from
        '@/components/search'`) does not reach the default-exported
        `DefaultSearchDialog`: needs default-export resolution across files.
  - [ ] The committed Vite bundles (`crates/mct-cli/src/web/*-dist/`) give
        23 candidates. `.mctignore` is git-ignored here, so excluding them
        is the user's local choice, not a repository change.
  - [x] Go, assertions and type switches: the type in `o.(Marker)` and in a
        `case Row, *Cfg:` is a `references` relation with the evidence a
        declared type gets; `nil` and predeclared types give none. Stacked on
        #442. Corpus: 1298 -> 1305 relations.
- [x] Consistent CLI and MCP output. The three CLI reports with an MCP
      twin read the same index and agree, now pinned by
      `crates/mct-cli/tests/cli_mcp_parity.rs`:
      - `dead-code` and `find_dead_code`: the same `(path, name, line)` set,
        whole and scoped (`src/util`, `src/util/`, `./src/util`);
      - `duplicates` and `find_duplicate_code`: the same members in the
        fixture's duplicate group, and matching group, candidate and
        below-threshold counts;
      - `status` and `get_indexing_status`: the same text, apart from the
        tool's `Last verified unchanged …` line for its own process.
      On this repository: 124 dead-code candidates from both (the tool pages
      them at its response budget, `truncated: true`, `next_offset: 62`), and
      127 duplicate groups (20 REAL, 107 SUSPICIOUS) from both. One
      difference is deliberate: the CLI applies review decisions only with
      `--reviewed`, and the tool always does (`crates/mct-cli/src/reviewed.rs`).
- [~] Evaluation suite covering every language: precision, coverage,
      performance and tokens.
  - [x] `suite-resolution.json` has labelled cases for C#, JavaScript and
        Bash, with separate cases for a repository target and an external one
        per language. Truth was run with `dotnet run`, Node and `bash`.
        JavaScript is 1.00. C# is
        0.50: `_notifier.Notify` reaches `INotifier.Notify`, and `id.Trim()`
        on a `string` is unresolved, not external. Bash is 0.00:
        `log_info` after `source "$(dirname "$0")/../lib/log.sh"` is
        ambiguous between `log.sh` and `other.sh`, and the builtin `printf`
        is unresolved. Nothing is wrong. These language-level scores summarize
        two separately baselined cases each, so an improvement in one cannot
        hide a regression in the other. Case-average accuracy changes when cases
        are split; compare label coverage across versions instead.
        None of the three misses is provable from one file, so none is
        forced:
        - `printf` can be redefined by a function in any script that
          sources this one or that it sources, so "builtin" rests on the
          name alone;
        - with `log.sh` and `other.sh` both defining `log_info`, only the
          `source` graph tells them apart. That is index-level resolution
          through `Imports`, a cross-cutting change that needs an issue
          first;
        - `id.Trim()` on a `string` reaches `System.String.Trim` only when an
          overload applies; otherwise C# falls back to an extension method,
          which a repository may declare.
  - [ ] Kotlin, Go, PHP and PowerShell: no `kotlinc`, `go`, `php` or `pwsh`
        here to run their truth.

## Block 5: deliveries

- [x] Changes split into stacked PRs (#324 → #345), each with tests,
      measurements and a merge-danger note.
- [ ] Rebase the stack as PRs merge. No PR is merged without authorization.

## Done when

The criteria from the plan:

- [ ] D2–D9 are fixed, or their unavoidable limits are justified.
- [ ] Resolution is backed by positive and negative tests.
- [x] The enriched model is implemented and verified.
- [x] The SQLite migrations work.
- [ ] Every supported parser has reviewed, documented coverage.
- [x] Searches and the MCP context use the new metadata. On a scratch Rust
      project (`util::helper()` called from `run`), `find_callers`,
      `find_references` and `impact_analysis` return `resolution`,
      `evidence`, `candidates` and `targets` per relation
      (`resolved,declared,1,L2 in util`), and `build_context_pack` lists the
      callees with the signature of the definition each resolves to. Pinned
      by `mct-index/tests/relation_resolution.rs` and
      `mct-cli/tests/cli_mcp_parity.rs`.
- [ ] The relevant tests pass.
- [ ] No unjustified performance or token regression.
- [x] The changes are organized in reviewable PRs.
- [ ] The documentation reflects the real state of the project.
