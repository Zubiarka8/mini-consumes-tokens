# Parser testing guides

Use these guides to select tests for a language, library or framework. They
are reusable prompts, not claims that a feature is supported or a requirement
to implement every case.

- [Language test plan](language-test-plan.md): syntax, symbols, relations,
  errors and multi-file examples.
- [Library test plan](library-test-plan.md): library conventions, framework
  behavior and projects that exercise them.
- [Store project blueprint](store-project.md): a reusable application context
  and hierarchy for equivalent test projects in different languages.

Start with the applicable [capability specifications](../../../../specs/README.md)
and the existing [parser checklists](../checklists/by-language.md). Select cases
relevant to the change, mark inapplicable cases with a reason, and link each
selected case to its test or record it as pending in the change's normal
tracking. Keep coverage status in the existing checklists and framework records;
these guides do not replace them.

Keep focused parser tests close to the code they exercise. Multi-file project
fixtures and integration tests belong under the language crate's `tests/`;
preserve existing corpus, snapshot and fixture paths during organizational
refactors. A general-language project can go directly under `tests/<project>/`;
a library-specific project can go under `tests/libraries/<library>/<project>/`.
Those directories hold test inputs; Cargo discovers Rust integration tests only
when they are connected through an appropriate test target or module.
