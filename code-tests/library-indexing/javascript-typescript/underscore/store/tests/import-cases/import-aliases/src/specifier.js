import { default as U } from "underscore";

export function viaSpecifierAlias(rows) {
  return U.map(rows, String);
}
