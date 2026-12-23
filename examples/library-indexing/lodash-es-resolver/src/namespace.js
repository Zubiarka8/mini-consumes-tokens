import * as _ from "lodash-es";

export function viaNamespace(rows) {
  return _.map(rows, String);
}
