// Regenerates src/vendor/modernizr-custom.js, the browser bundle imported by the favorites script.
// Only the `fetch` detect is built: it is the single capability the enhancement needs.
import { writeFileSync, mkdirSync } from "node:fs";
import modernizr from "modernizr";

const config = {
  minify: true,
  options: [],
  "feature-detects": ["network/fetch"],
};

mkdirSync("src/vendor", { recursive: true });
modernizr.build(config, (result) => {
  writeFileSync("src/vendor/modernizr-custom.js", result);
});
