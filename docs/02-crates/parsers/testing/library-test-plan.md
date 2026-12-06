# Library and framework test plan

Use this guide for a library or framework in any supported language. Start
with the [library capability specs](../../../../specs/capabilities/library-support/spec.md),
the [implementation map](../../../01-architecture/library-support.md) and the
[library checklist](../checklists/by-library.md). A library folder alone does
not establish production support.

Select cases supported by the library's real conventions and the change's
scope. For each, record an example, expected indexed result and test; explain
inapplicable cases and known limits.

## Candidate cases

- **Identification:** imports, aliases, package names and dependency manifests
  that matter to the feature, including similarly named unrelated code.
- **Declarations and registration:** library-specific decorators, annotations,
  components, plugins, models or callbacks, as applicable; check symbol kinds
  and ownership against ordinary language behavior.
- **Relations and conventions:** registrations, entry points, dependency
  injection, routes, events or other convention-based relationships. Cover
  both recognized patterns and close negative cases.
- **Cross-file behavior:** imports, configuration and linked templates or
  assets when relevant; include unresolved and ambiguous targets.
- **Variants:** common alternative syntax, aliases, nesting and representative
  versions when their behavior differs. State the tested version or source
  of the convention when that affects the result.
- **Errors and boundaries:** incomplete or malformed files, missing optional
  configuration and unrelated uses of the same names. Verify the parser
  reports errors safely and never executes the input.
- **Project example:** a small realistic application exercising the selected
  conventions together. Assert representative symbols and relations through
  index or tool queries, not just successful parsing.

Use focused tests for individual extraction rules and project fixtures for
integration. Keep dependency installation and execution unnecessary for parser
tests; use literal fixtures when runtime behavior is outside the parser's scope.

## Reusable case record

| Case / feature ID | Example or project | Expected result | Test or pending | Applicability / limitation |
| --- | --- | --- | --- | --- |
| Example: route registration | Route and handler files | Expected route and handler relation | Link to test | Framework convention |

Update the existing framework coverage and corpus records when behavior
changes, and the parser checklists when the repository rules require them.
