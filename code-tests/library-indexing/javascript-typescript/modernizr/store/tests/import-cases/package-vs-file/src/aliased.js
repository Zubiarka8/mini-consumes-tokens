// Same npm export as named.js, bound to a different local name.
import { build as compile } from "modernizr";

export function viaAliased(done) {
  compile({ "feature-detects": ["es6/promises"] }, done);
}
