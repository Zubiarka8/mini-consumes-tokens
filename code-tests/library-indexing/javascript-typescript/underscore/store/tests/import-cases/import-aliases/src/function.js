import { map as collect } from "underscore";

export function viaFunctionAlias(rows) {
  return collect(rows, String);
}
