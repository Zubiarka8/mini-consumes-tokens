import _ from "lodash-es";

export function viaDefault(rows) {
  return _.map(rows, String);
}
