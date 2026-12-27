import { build } from "modernizr";

export function viaNamed(done) {
  build({ "feature-detects": ["es6/promises"] }, done);
}
