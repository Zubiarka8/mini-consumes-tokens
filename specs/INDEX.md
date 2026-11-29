# Spec index

Every spec in this directory. Update this file in the PR that adds, closes or
withdraws a spec. How the directory works: [README.md](README.md).

## Capability specs

| Capability | Spec | IDs | Status | Main sources |
|---|---|---|---|---|
| Language support, common | [language-support/spec.md](capabilities/language-support/spec.md) | `LS`, `LSX` | Draft, not reviewed yet (2026-11-29) | [CONTRIBUTING](../CONTRIBUTING.md#adding-a-new-language), [language crate base](../docs/06-templates/lang-crate-base.md), [ADR-004](../docs/01-architecture/adrs/004-grammar-version-requirements.md), [ADR-051](../docs/01-architecture/adrs/051-language-parser-hooks.md) |
| Programming languages | [programming-language.md](capabilities/language-support/programming-language.md) | `LSP` | Draft, not reviewed yet (2026-11-29) | [features.md, code languages](../docs/02-crates/parsers/features.md#code-languages) |
| Markup and style languages | [markup-language.md](capabilities/language-support/markup-language.md) | `LSM` | Draft, not reviewed yet (2026-11-29) | [features.md, markup](../docs/02-crates/parsers/features.md#markup-and-style-languages) |
| Other formats | [other-format.md](capabilities/language-support/other-format.md) | `LSO` | Draft, not reviewed yet (2026-11-29) | [library support](../docs/01-architecture/library-support.md), [ADR-051](../docs/01-architecture/adrs/051-language-parser-hooks.md) |
| Library support | [library-support/spec.md](capabilities/library-support/spec.md) | `LIB` | Draft, not reviewed yet (2026-11-29) | [library support](../docs/01-architecture/library-support.md), [library module template](../docs/06-templates/library-module-template.md) |
| Framework support | [framework-support.md](capabilities/library-support/framework-support.md) | `LIBF` | Draft, not reviewed yet (2026-11-29) | [ADR-027](../docs/01-architecture/adrs/027-possible-entry-points.md), [ADR-038](../docs/01-architecture/adrs/038-declared-join-points.md) |
| Dead code | [dead-code/spec.md](capabilities/code-analysis/dead-code/spec.md), [examples](capabilities/code-analysis/dead-code/examples.md) | `DC` | Draft, not reviewed yet (2026-11-29) | [ADR-023](../docs/01-architecture/adrs/023-mcp-dead-code-reviews.md), [ADR-027](../docs/01-architecture/adrs/027-possible-entry-points.md), [ADR-038](../docs/01-architecture/adrs/038-declared-join-points.md), [MCP protocol spec](../docs/01-architecture/mcp-protocol-spec.md#review-aware-mcp-dead-code-findings) |

The capability specs describe behavior that exists on `main` on 2026-11-29.
They add no new rule. Where a requirement states a recommendation rather than
a rule found in a source, it is marked **[Rec]**
([Rules and recommendations](README.md#rules-and-recommendations)).

## Change specs

| Date | Change | Capability | Status |
|---|---|---|---|
| | None yet | | |

## Templates

| Template | Use |
|---|---|
| [spec.md](templates/spec.md) | Every change folder: categories, requirement IDs applied, specific requirements, decisions, limits, acceptance |
| [examples.md](templates/examples.md) | Optional: input and what the index must hold afterwards, plus what it must not produce |
| [plan.md](templates/plan.md) | Optional: order of work and checkpoints |
| [tasks.md](templates/tasks.md) | Optional: small tasks with acceptance and verification |
| [risks.md](templates/risks.md) | Optional: risk register `R-n` |

Each optional file can be a section of `spec.md` instead
([Sizes](README.md#sizes)).
