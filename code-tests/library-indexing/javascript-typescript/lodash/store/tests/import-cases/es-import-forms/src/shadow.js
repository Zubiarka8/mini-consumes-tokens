import _ from "lodash-es";

export function viaShadow(_, rows) {
  return _.map(rows, String);
}
