# GSAP named imports and project files

This fixture records how MCT links a named import from `"gsap"` when the project
has a file that could be mistaken for the package. It documents current
behavior, including wrong links; it changes no resolver and `../../check.py` does
not run it.

The importers are `named.js` (`{ gsap }`), `aliased.js` (`{ gsap as motion }`)
and `rebound.js` (`{ TweenMax as gsap }`), all from `"gsap"`, plus `relative.js`
(`{ gsap }`) and `relative-aliased.js` (`{ gsap as motion }`) from
`./lib/<name>.js`. The project module is `gsap.js` or `helpers.js` and defines
`local.from`, exported as `gsap` or, for npm importers only, as `motion`.

## Observed results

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

## Runtime check

`run.mjs` prints whether each call ran the package or the project's `from`. With
`gsap` 3.15.1 on Node 24.12.0 it printed `function` for `viaNamed`, `viaAliased`
and `viaRebound`, and `project` for the two relative importers. It covers the
`gsap.js` layout only. Run it in a copy so nothing is installed in the checkout:

```sh
W=$(mktemp -d)
cp -R package.json src run.mjs "$W"
(cd "$W" && npm install --ignore-scripts && node run.mjs)
```

## Replay

`replay.sh` indexes nine temporary copies and prints the rows behind the table.
`expected-output.txt` is its exact output, recorded with a debug `mct-cli` 0.4.0
built from the crates of `9d7803d0` (plus one added test file). From this
directory:

```sh
sh replay.sh <path to mct-cli> | diff - expected-output.txt
```
