import Modernizr, { build } from "./lib/modernizr.js";

export function viaLocalNamed(done) {
  build({}, done);
}

export function viaLocalMember(done) {
  Modernizr.build({}, done);
}
