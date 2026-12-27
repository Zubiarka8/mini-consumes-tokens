// The npm package is the Node builder, not the browser `Modernizr` global.
import Modernizr from "modernizr";

export function viaMember(done) {
  Modernizr.build({ "feature-detects": ["es6/promises"] }, done);
}
