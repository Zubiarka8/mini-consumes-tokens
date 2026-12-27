import _ from "lodash";

export function control(rows) {
  return _.map(rows, String);
}
