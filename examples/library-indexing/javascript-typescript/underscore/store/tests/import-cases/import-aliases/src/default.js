import U from "underscore";

export function viaDefaultAlias(rows) {
  return U.map(rows, String);
}
