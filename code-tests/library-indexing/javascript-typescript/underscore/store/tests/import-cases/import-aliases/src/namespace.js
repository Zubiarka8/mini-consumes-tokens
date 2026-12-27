import * as U from "underscore";

export function viaNamespaceAlias(rows) {
  return U.map(rows, String);
}
