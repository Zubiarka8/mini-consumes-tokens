import U from "./vendor/helpers.js";

export function viaOtherModule(rows) {
  return U.map(rows, String);
}
