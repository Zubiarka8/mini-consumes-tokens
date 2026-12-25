import U = require("underscore");

function viaImportEquals(rows: number[]) {
  return U.map(rows, String);
}

export = { viaImportEquals };
