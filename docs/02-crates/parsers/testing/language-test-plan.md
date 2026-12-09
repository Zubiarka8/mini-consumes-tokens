# Language test plan

Use this guide to choose cases for a language parser or an incremental change.
The [language capability specs](../../../../specs/capabilities/language-support/spec.md)
and their category files define the applicable requirements. Check existing
[feature status](../checklists/by-language.md) before adding coverage.

For each applicable case, identify the input, expected indexed output and test
that proves it. Mark unsupported or inapplicable constructs explicitly instead
of treating an omitted test as coverage.

## Candidate cases

- **Declarations:** functions, types, methods, fields and variables supported by
  the language; nested declarations, visibility and language-specific forms.
- **Relations:** calls, references, inheritance and implementations where
  meaningful, including qualified names, aliases, shadowing and ambiguity.
- **Modules:** imports and exports, relative paths, multiple files and unresolved
  or external dependencies; include re-exports when the language supports them.
- **Syntax:** idiomatic constructs, annotations, generics, async and other
  language-specific syntax where applicable, plus comments and strings that
  resemble code but must not create symbols.
- **Boundaries:** empty input, valid minimal input, malformed syntax and unusual
  nesting. Verify syntax errors are reported without panics or executing input.
- **Locations:** names, kinds, file paths and source ranges for representative
  declarations and relations, including multibyte text when relevant.
- **Integration:** index a small multi-file project and verify representative
  symbols and relations through the relevant index or tool queries. Add
  dead-code or duplicate cases only when those behaviors are in scope.

Use small examples for isolated regressions and a realistic project for
cross-file behavior. Keep the fixture's dependencies unnecessary to parsing: the
parser must not install or execute the project. Document intentional malformed
inputs separately from unexpected failures.

## Reusable case record

| Case / feature ID | Input or project | Expected result | Test or pending | Applicability / limitation |
| --- | --- | --- | --- | --- |
| Example: aliased import | Two source files | Reference resolves to the imported declaration | Link to test | Applies when aliases exist |

Record authoritative feature status in the existing checklists and follow the
repository's checklist update rules when adding a parser or tool feature.
