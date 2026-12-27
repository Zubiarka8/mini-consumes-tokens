import * as R from "lodash-es";

export function viaAlias(rows) {
  return R.map(rows, String);
}
