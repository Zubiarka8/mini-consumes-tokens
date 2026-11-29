# Domain-Driven Design (DDD)

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).

## 1. Definition and objective

Domain-Driven Design, introduced by Eric Evans **[Evans-DDD, not read]**,
builds software around a model of its domain, expressed in a language shared
by the people who build and use it. Its central structural pattern is the
*bounded context*: "DDD deals with large models by dividing them into
different Bounded Contexts and being explicit about their interrelationships"
**[Fact, Fowler-BC]**.

**Strategic concepts** (how the system is divided):
- *Ubiquitous language*: one set of terms used in code, docs, tests and
  conversation within a context.
- *Bounded context*: a boundary inside which one model and one language hold.
  The same word may mean different things in two contexts.
- *Context map*: the relationships between contexts (shared kernel,
  upstream/downstream, conformist, anti-corruption layer, open host service).

**Tactical concepts** (inside a context), checked against a secondary source
**[secondary: Wikipedia "Domain-driven design"]** and Fowler **[Fact, Fowler-VO]**:
- *Entity*: "an object defined not by its attributes, but its identity".
- *Value object*: equal by the value of its properties; "value objects should
  be immutable".
- *Aggregate*: a cluster of objects bound by a root entity; changes go through
  the root, which protects the cluster's invariants.
- *Domain event*: something that happened that other parts react to.

**The domain of this repository** is code intelligence for agents: source
files, symbols, relations and their resolution, findings (dead code,
duplicates), review decisions, token budgets, and the tools that serve them.

**What it solves.** The same word used for different things across crates;
crate boundaries eroded by convenience; rules about identity scattered over
callers.

**Expected results.** A glossary that matches the code; changes that respect
the crate boundaries; rules about identity and validity held by the types that
own them.

**Not to be confused with:**
- *BDD's shared language* ([guide](bdd.md)): BDD uses the language; DDD
  defines it and draws the boundaries where it holds.
- *Microservices*: bounded contexts here are crates and modules in one
  workspace, not services.
- *Applying every tactical pattern*: repositories, factories and domain
  services are optional. Plain Rust structs and functions are the norm here.

## 2. Applicability

**Use it** when a change adds a concept (a new finding kind, a new relation
evidence), renames a domain term, moves logic between crates, or changes what
identifies something (a review identity, a canonical path). **[Repo]** The
crate boundaries are rules here: "Each crate has one job: `mct-core` does not
know SQLite, and a `mct-lang-*` crate knows neither SQLite nor MCP"
([AGENTS.md](../../AGENTS.md#code-style)). Those are bounded contexts in
practice.

**Full use is not justified** for parser work inside one language crate that
only adds symbols of existing kinds, bug fixes, and changes with no new term.

**Tailoring by size.**

| Size | Form |
|---|---|
| S | Use existing glossary terms; no new ones without a definition |
| M | Check the context map for the crates touched; add glossary terms; place new logic in the owning context |
| H | As M, plus an explicit model of the entities, value objects and aggregate invariants in the spec or ADR, reviewed with the PR |

**Benefits.** Fewer misunderstandings; changes land in the right crate;
invariants protected once.

**Costs.** Naming discussions; keeping the glossary current.

**Limitations.** DDD is strongest where the domain is rich. Much of this
repository is infrastructure (tree-sitter walking, SQLite I/O) where DDD adds
little beyond boundaries.

**Frequent mistakes.**
- Adding a struct for every concept ("anemic" wrappers that hold no rule).
- Leaking one context's type into another to save a conversion (a dashboard
  type inside `mct-index`).
- Two names for one thing ("candidate" and "finding" used interchangeably
  where they differ).

## 3. Process

| Step | Input | Activity | Who | Output |
|---|---|---|---|---|
| 1. Name the concepts | Requirement | List nouns and verbs of the change; look them up in the glossary and the code (`search_symbols_like`, `find_symbol`) | Contributor | Term list: known, conflicting, new |
| 2. Locate the context | Term list, context map | Decide which context owns each concept | Contributor | Owner per concept |
| 3. Check relationships | Context map | Which contexts consume it; through which interface | Contributor | Interfaces touched |
| 4. Model | Concepts | Entity or value? identity? invariants? aggregate root? | Contributor | Model sketch |
| 5. Review | Sketch, terms | Put names and boundaries in the spec or PR; ask the maintainer only when two meanings conflict or a concept fits no context | Contributor, reviewer | Reviewable model |
| 6. Implement | Model | Types in the owning crate; conversions at the boundary; tests for invariants | Contributor | Code, tests |
| 7. Update language | Agreed terms | Glossary, docs, tool descriptions in the same PR | Contributor | Glossary diff |

**Context map of this repository [Repo, derived from AGENTS.md "Architecture"].**

| Context | Crates / modules | Core terms | Relationship |
|---|---|---|---|
| Source model | `mct-core` | `SourceFile`, `ParsedFile`, symbol, relation, `LanguageParser` | Shared kernel: every other crate depends on it; a `LanguageParser` change needs an issue first |
| Parsing | `mct-lang-*`, `mct-tree-sitter`, `mct-languages` | parser, grammar, walker, registry | Downstream of the source model; one context per language, sharing grammar-neutral helpers |
| Indexing | `mct-index` (schema, reindex, queries, path catalog) | index, generation, writer, resolution, catalog row | Downstream of the source model; upstream of every surface |
| Manifests | `mct-index/src/manifests/` | manifest, dependency, ecosystem | Anti-corruption layer: each ecosystem format is translated into `ManifestDependency` |
| Reviews | `mct-index::reviews` | finding, review decision, state, kind, identity, fingerprint, store | Inside `mct-index`, with its own language; consumed by dashboard, CLI and MCP |
| Tool protocol | `mct-mcp-server` | tool, contract (`PRE`/`POST`/`EFFECTS`), budget, batch | Open host service to MCP clients; published language in `tools.ttc` and the protocol spec |
| Presentation | `mct-cli` (CLI, dashboard adapter `web/reviews.rs`), `mct-obsidian` | page, note, atlas | Downstream; the atlas conforms to the index through the post-reindex hook ([ADR-013](../01-architecture/adrs/013-obsidian-vault-location.md)) |
| Evaluation | `mct-eval` | suite, case, baseline, metric | Downstream; measures the tool protocol |

**Decision points.**
- A concept fits no context: question the concept, or propose a context in an
  ADR.
- A change to the `LanguageParser` trait: issue first **[Repo]**. Another
  change to the `mct-core` model reaches every crate, so consider an issue
  **[Rec]**; it is not a repository rule.
- Two contexts need the same concept with different rules: keep two types and
  translate at the boundary.

**Changes and surprises.** A renamed term is renamed everywhere in one PR
(code, docs, tool descriptions, glossary) or not at all; a half-renamed term
is worse than the old name. If code uses a term differently from the
glossary, record it and ask which one is right.

**Agents.** An agent looks terms up with the project's MCP tools before
inventing names, adds glossary entries in English, and asks before moving
logic across crates.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| Term list | M, H | Known, conflicting and new terms for the change |
| [Glossary](../00-system/glossary.md) entries | When a term is new or clarified | The ubiquitous language |
| Context map (above) | Updated when a context or relationship changes | Where things belong |
| Model sketch | H | Entities, value objects, aggregate, invariants, events |

**Glossary gaps found while writing this guide [Rec].** The code and ADRs use
these terms, and the glossary does not define them yet: *finding*,
*candidate*, *review decision*, *review state*, *identity* and *fingerprint*
(of a finding), *possible entry point*, *external* (call), *resolution
evidence*, *generation*, *path catalog*. Adding them needs definitions checked
against the code and ADRs; that is left as a pending decision in the
[selection guide](selection-guide.md#8-pending-decisions).

**Template: model sketch.**

```markdown
### Model: <concept>
Context: <owning context>    Consumers: <contexts and their interface>

| Element | Kind | Identity / equality | Invariants | Owner type |
|---|---|---|---|---|
| <name> | entity / value / aggregate root / event | <what identifies it, or "by value"> | <rules> | <crate::Type> |

Terms (glossary): <term>: <definition in one sentence>
Boundary translations: <type in context A> → <type in context B>, at <module>
```

Field purpose: *Kind* decides whether identity or value matters; *Invariants*
say what the owner type must protect; *Boundary translations* stop types
leaking between contexts.

## 5. Applied example

**Illustrative example.** The finding kind "unused import", its identity rule
and the model below are *(invented)*. The reviews module (`Kind`, `State`,
`Visibility`, `FindingKeys`, `duplicate_findings`, `dead_code_findings`), the
review store and the dashboard adapter are real
([ADR-019](../01-architecture/adrs/019-shared-review-decisions.md),
[ADR-023](../01-architecture/adrs/023-mcp-dead-code-reviews.md)).

**Need.** Users want to dismiss reported unused imports the way they dismiss
dead code, in the dashboard, the CLI and over MCP.

**Terms.**
- Known: *finding*, *review decision*, *state*, *hidden*.
- Conflicting: the issue says "warning"; the code says "finding". Decision:
  "finding" (the reviews context's term); "warning" is reserved for
  `ReindexReport::warnings`, a different concept in the indexing context.
- New: *unused import* (a finding whose subject is an import relation with no
  referenced name). Definition goes to the glossary.

**Context.** Reviews owns the decision and the identity. Indexing owns the
detection. Dashboard, CLI and MCP consume both.

**Model sketch.**

| Element | Kind | Identity / equality | Invariants | Owner |
|---|---|---|---|---|
| Unused-import finding | value | by value: file, imported name, range | Derived from the index; never stored | `mct-index` (detection) |
| Finding keys | value | identity string + fingerprint | Same finding gets the same identity across reindexes; a homonym added elsewhere does not inherit it | `reviews::FindingKeys` (existing type) |
| Review decision | entity | kind + identity | One current state per identity | reviews store |
| Review store | aggregate root | the file | Writes under the lock; history append-only; unknown kinds are kept, not dropped | reviews store |

**Decisions.**
- A new `Kind` variant is a stored-format change: H, so the change also goes
  through [risk-driven](risk-driven.md) (older binaries reading an unknown
  kind) and an ADR.
- The identity rule follows the existing pattern: the identity functions in
  `reviews/identity.rs` produce `FindingKeys` from index data; a new
  `unused_import_findings` *(invented)* sits next to them.
- The dashboard does not compute identities: it calls the reviews context, as
  `web/reviews.rs` does for duplicates and dead code.

**Verification.** Invariant tests in the reviews module (stable identity
across reindex, homonym does not inherit, unknown kind survives a write);
glossary diff in the PR; `find_references` on the new `Kind` variant shows
uses only in the reviews context and its consumers.

## 6. Pseudocode

Illustrative pseudocode for placing a change in the model.

```text
PROCEDURE ddd_change(change)
  terms ← nouns_and_verbs(change.requirement)
  FOR EACH t IN terms
    meaning_glossary ← glossary.lookup(t)
    meaning_code ← search_symbols_like(t) ∪ find_symbol(t)   # project MCP tools
    IF meaning_glossary = none AND meaning_code = none
      t.status ← new; t.definition ← draft
    ELSE IF meaning_glossary ≠ meaning_code
      t.status ← conflicting; ASK maintainer "which meaning?"
    ELSE t.status ← known

  FOR EACH concept IN concepts(change)
    concept.owner ← context_map.owner_of(concept)
    IF concept.owner = none THEN ASK "new context, or wrong concept?"
    IF concept changes the LanguageParser trait
      RAISE "cross-cutting change: issue first"   # AGENTS.md
    ELSE IF concept.owner = "source model"
      note "shared kernel: consider an issue"

    concept.kind ← IF identity matters THEN entity ELSE value
    concept.invariants ← rules_that_must_always_hold(concept)
    IF concept groups others WITH shared invariants
      concept.kind ← aggregate_root

  FOR EACH consumer IN context_map.consumers_of(change)
    IF consumer would import an internal type of the owner
      add translation AT boundary                 # no type leakage

  IF any concept changes stored data THEN add risk_driven TO selected methods
  implement; test invariants; update glossary, docs, tool descriptions
  RETURN model_sketch, glossary_diff
```

For the example: "warning" is conflicting and resolved to "finding", the
owner is the reviews context, the store is the aggregate root, and the stored
`Kind` change adds risk-driven development.

## 7. Verification and quality

**Criteria.**
- Every term in the change is in the glossary or defined in the PR.
- New logic sits in the owning crate; no crate gains a dependency its job
  forbids.
- Identity and invariants live in one owner type, with tests.
- Docs, tool descriptions and code use the same terms.

**Evidence and limits.** `get_dependency_graph` and `find_references` show
whether types leaked across crates; tests show invariants hold. Whether the
model is *right* is a judgment for the maintainer.

**Common failures.**

| Failure | Signal |
|---|---|
| Leaking types | `get_dependency_graph` shows a new import from a presentation crate into `mct-index` |
| Synonym drift | Two words for one concept in one PR |
| Scattered identity | Several callers build the same identity string by hand |
| Anemic wrapper | A new struct with no invariant and no behavior |

### Checklist

- [ ] Terms looked up; conflicts resolved with the maintainer
- [ ] Owning context chosen from the context map
- [ ] No `LanguageParser` change without an issue; other shared-kernel changes considered for one
- [ ] Entities, values, aggregate and invariants named (H)
- [ ] Boundary translations instead of leaked types
- [ ] Glossary and docs updated in the same PR

## 8. Relation to other methodologies

- **[BDD](bdd.md)** and **[documentation-driven](documentation-driven.md)**
  use the language DDD maintains.
- **[Design by Contract](design-by-contract.md)**: invariants of value objects
  and aggregates are contracts; test them as properties.
- **[Requirements](requirements-driven.md)**: requirements use glossary terms;
  a new term found there starts a DDD step.
- **[Risk-driven](risk-driven.md)**: aggregates over stored data are where
  data-loss risks sit.
- **[SDD](sdd.md)**: the model sketch goes in the spec for H changes.
- Conflict: DDD may suggest a new type; the codebase favors plain structs.
  Introduce a type only when it holds an invariant callers would otherwise
  break.
