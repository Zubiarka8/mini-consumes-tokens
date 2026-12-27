import { map } from "lodash-es";

export function viaNamed(rows) {
  return map(rows, String);
}
