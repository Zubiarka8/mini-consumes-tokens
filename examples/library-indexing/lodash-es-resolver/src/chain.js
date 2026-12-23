import _ from "lodash-es";

export function viaChain(rows) {
  return _.chain(rows).map(String).value();
}
