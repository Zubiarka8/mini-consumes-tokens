const U = require("underscore");

function viaRequire(rows) {
  return U.map(rows, String);
}

module.exports = { viaRequire };
