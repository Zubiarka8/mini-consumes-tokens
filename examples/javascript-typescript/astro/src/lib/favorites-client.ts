// Browser-side gate for the favorites toggle. The custom Modernizr build (src/vendor) sets
// `Modernizr.fetch`; without it the form keeps its plain POST-and-redirect behavior.
export function canToggleInPlace(win: {
  Modernizr?: { fetch?: boolean };
}): boolean {
  return win.Modernizr?.fetch === true;
}
