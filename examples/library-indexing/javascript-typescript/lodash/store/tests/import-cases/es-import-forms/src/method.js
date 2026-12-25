import map from "lodash-es/map.js";

export function viaMethod(rows) {
  return map(rows, String);
}
