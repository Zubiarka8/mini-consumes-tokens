# GSAP advanced indexing example

A landing page animated with GSAP 3, next to the basic [`gsap`](../gsap) example:

- `src/animations/hero.js` builds a `gsap.timeline({ defaults, onComplete })`
  with chained `.from()`/`.to()`, a position parameter and a registered effect.
- `src/animations/effects.js` registers `fadeUp` with `gsap.registerEffect`
  and `extendTimeline: true`.
- `src/animations/scroll.js` registers `ScrollTrigger` and creates triggers.
- `src/ui/page.js` scopes everything in `gsap.context` and `gsap.matchMedia`,
  and returns a cleanup that calls `ctx.revert()`.

The code follows the GSAP [timeline](https://gsap.com/docs/v3/GSAP/Timeline/),
[`gsap.registerEffect`](https://gsap.com/docs/v3/GSAP/gsap.registerEffect()),
[`gsap.context`](https://gsap.com/docs/v3/GSAP/gsap.context()),
[`gsap.matchMedia`](https://gsap.com/docs/v3/GSAP/gsap.matchMedia()) and
[ScrollTrigger](https://gsap.com/docs/v3/Plugins/ScrollTrigger/) docs. The GSAP
repository was used as a reference only.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test examples/library-indexing/javascript-typescript/gsap-advanced/indexing.test.mjs examples/library-indexing/javascript-typescript/gsap-advanced/tests/*.test.mjs
```

The timing tests run without installing GSAP.
