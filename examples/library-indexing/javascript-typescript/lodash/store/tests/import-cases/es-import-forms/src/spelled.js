import * as _ from "lodash_es";

export function viaSpelled(rows) {
  return _.map(rows, String);
}
