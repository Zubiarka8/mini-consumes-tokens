import { List } from "./list.js";

export function viaProject() {
  return new List().map(String);
}
