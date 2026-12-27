import _ from "underscore";

export function viaControl(rows) {
  return _.map(rows, String);
}
