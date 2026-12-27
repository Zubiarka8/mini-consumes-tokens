import U from "lodash-es";

export function viaDefaultAlias(rows) {
  return U.map(rows, String);
}
