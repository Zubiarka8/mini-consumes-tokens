# Parser testing guides

Use these guides to select tests for a language, library or framework. They
are reusable prompts, not claims that a feature is supported or a requirement
to implement every case.

- [Language test plan](language-test-plan.md): syntax, symbols, relations,
  errors and multi-file examples.
- [Library test plan](library-test-plan.md): library conventions, framework
  behavior and projects that exercise them.
- [Store project blueprint](../../../../code-tests/projects/store/README.md): a reusable application context
  and hierarchy for equivalent test projects in different languages.

Start with the applicable [capability specifications](../../../../specs/README.md)
and the existing [parser checklists](../checklists/by-language.md). Select cases
relevant to the change, mark inapplicable cases with a reason, and link each
selected case to its test or record it as pending in the change's normal
tracking. Keep coverage status in the existing checklists and framework records;
these guides do not replace them.

Keep focused parser tests close to the code they exercise, and existing corpus,
snapshot and integration fixtures under the language crate's `tests/`. Put
standalone multi-file test projects under [code-tests](../../../../code-tests/README.md):
`code-tests/<language>/<project>/` for a language project, or
`code-tests/<language>/<library>/<project>/` for a library-specific project.
These projects are test inputs; Cargo discovers Rust integration tests only
when they are connected through an appropriate test target or module.
