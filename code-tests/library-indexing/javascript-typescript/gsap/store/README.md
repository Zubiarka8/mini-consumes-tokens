# GSAP store example

A small catalogue animated with GSAP 3, used to check what MCT indexes.

- `src/app.js` and `src/animations/catalog.js`: card and catalogue animations.
- `src/animations/hero.js`: a `gsap.timeline({ defaults, onComplete })` with
  chained `.from()`/`.to()`, a position parameter and a registered effect.
- `src/animations/effects.js`: registers `fadeUp` with `gsap.registerEffect`
  and `extendTimeline: true`.
- `src/animations/scroll.js`: registers `ScrollTrigger` and creates triggers.
- `src/ui/page.js`: scopes animations in `gsap.context` and `gsap.matchMedia`,
  and returns a cleanup that calls `ctx.revert()`.
- `src/data`, `src/services`, `src/ui/render.js`: catalogue data and rendering.

The code follows the GSAP [timeline](https://gsap.com/docs/v3/GSAP/Timeline/),
[`gsap.registerEffect`](https://gsap.com/docs/v3/GSAP/gsap.registerEffect()),
[`gsap.context`](https://gsap.com/docs/v3/GSAP/gsap.context()),
[`gsap.matchMedia`](https://gsap.com/docs/v3/GSAP/gsap.matchMedia()) and
[ScrollTrigger](https://gsap.com/docs/v3/Plugins/ScrollTrigger/) docs.

## Checks

Run every command from the repository root, with Node 24 or newer.

```sh
cargo build -p mct-cli
S=code-tests/library-indexing/javascript-typescript/gsap/store
node --test $S/indexing.test.mjs $S/tests/*.test.mjs
sh $S/tests/import-cases/import-bindings/replay.sh target/debug/mct-cli |
  diff - $S/tests/import-cases/import-bindings/expected-output.txt
sh $S/tests/import-cases/package-vs-file/replay.sh target/debug/mct-cli |
  diff - $S/tests/import-cases/package-vs-file/expected-output.txt
python3 code-tests/library-indexing/check.py target/debug/mct-cli
```

The unit tests use stubs and run without installing GSAP. They check
configuration and timing, not browser animation; the page itself was not run in
a browser.

## Import cases

`tests/import-cases/` records how MCT links imports when a project file could be
mistaken for the `gsap` package. It documents current behavior, including wrong
links. Each case has its own project `gsap.js`, so `.mctignore` keeps the
folder out of the store index, and `replay.sh` indexes temporary copies holding
only that case's files. `expected-output.txt` is the exact output of
`replay.sh`.

### Which local binding links to a project file

In `import-bindings/`, `named.js` imports `{ gsap }`, `aliased.js`
`{ gsap as motion }` and `rebound.js` `{ TweenMax as gsap }` from `"gsap"`;
`relative.js` (`{ gsap }`) and `relative-aliased.js` (`{ gsap as motion }`)
import from `./lib/<name>.js`. The project module is `gsap.js` or `helpers.js`
and defines `local.from`, exported as `gsap` or, for npm importers only, as
`motion`.

| Project module | Importer | `imports` row for the binding | File edge | `from` call |
|---|---|---|---|---|
| none | the three npm importers | `unresolved` | none | `external` |
| `gsap.js`, either export | `{ gsap }`, `{ TweenMax as gsap }` | `resolved,declared` to `src/lib/gsap.js:1` | to `src/lib/gsap.js` (false) | `external` |
| `gsap.js`, either export | `{ gsap as motion }` | `motion`, `unresolved` | none | `external` |
| `helpers.js`, either export | the three npm importers | `unresolved` | none | `external` |
| `gsap.js` | relative `{ gsap }` | `resolved,declared` to `src/lib/gsap.js:1` | to `src/lib/gsap.js` | `external`, not `src/lib/gsap.js:2` |
| `gsap.js` | relative `{ gsap as motion }` | `motion`, `unresolved`; a second row named `gsap` at column 1 is `resolved` to `src/lib/gsap.js:1` | to `src/lib/gsap.js`; `motion` also listed as external | `external`, not `src/lib/gsap.js:2` |
| `helpers.js` | relative `{ gsap }` or `{ gsap as motion }` | `unresolved` | to `src/lib/helpers.js`; the binding also listed as external | `resolved,name` to `src/lib/helpers.js:2` |

`find_callers from` and `find_references from` return the same rows as
`find_calls`. `find_symbol gsap` returns the `module` symbol `src/lib/gsap.js:1`
when that file exists and nothing for `helpers.js`, even when `helpers.js`
exports `gsap`. `find_symbol motion` returns nothing in every case.

So the local binding and the file basename each change the npm result: aliasing
to `motion` or renaming the file to `helpers.js` removes the false link and
edge. The imported export name does not (`TweenMax as gsap` links too), and
neither does the name the project file exports. This was observed for these
forms only. The inferred cause, not traced in the resolver, is that the binding
name is matched against the file-stem module symbol.

Not probed: namespace imports, `require`, re-exports, TypeScript, a default
import bound to another name, and a `motion` export with a relative importer.

### Default imports of the package and of a file

`package-vs-file/` uses default imports: `control.js` from `"gsap"`,
`relative.js` from `./lib/gsap.js` and `plain.js` from `./lib/helpers.js`.

| Indexed together | Importer | Import | `from` call |
|---|---|---|---|
| `relative.js`, `lib/gsap.js` | `relative.js` | `resolved,declared` to `src/lib/gsap.js:1` | `external` (wrong) |
| `plain.js`, `lib/helpers.js` | `plain.js` | `unresolved`, file edge to `src/lib/helpers.js` | `resolved,name` to `src/lib/helpers.js:2` |
| `control.js` alone | `control.js` | `unresolved`, external | `external` |
| all five files | `control.js` | `resolved,declared` to `src/lib/gsap.js:1` (wrong) | `external` |
| all five files | `plain.js` | `unresolved` | `ambiguous` between `gsap.js:2` and `helpers.js:2` |

## Runtime check

Each case's `run.mjs` prints whether a call ran the package or the project's
`from`. It needs the case's `gsap` 3.15.1, so run it in a copy:

```sh
W=$(mktemp -d)
C=code-tests/library-indexing/javascript-typescript/gsap/store/tests/import-cases/import-bindings
cp -R $C/package.json $C/src $C/run.mjs "$W"
(cd "$W" && npm install --ignore-scripts && node run.mjs)
```
