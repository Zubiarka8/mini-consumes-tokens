// Test control, not part of the storefront: it exercises the Modernizr methods the production
// favorites gate does not need (`addTest`, `on`, `mq`, `prefixed`) so a storefront index can be
// checked against them. It is loaded only by tests/modernizr-methods.test.ts, after a Modernizr
// build that includes `mq` and `prefixed`, and is never imported by a page.
Modernizr.addTest("control-cookies", () => navigator.cookieEnabled === true);
Modernizr.on("control-cookies", (enabled) => {
  window.controlCookies = enabled;
});
window.controlNarrow = Modernizr.mq("(max-width: 600px)");
window.controlRaf = Modernizr.prefixed("requestAnimationFrame", window);
