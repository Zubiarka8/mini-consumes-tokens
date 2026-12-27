// Prints which `build` each caller ran: the npm builder returns JavaScript
// source, the project module returns an object.
import { viaAliased } from "./src/aliased.js";
import { viaLocalMember, viaLocalNamed } from "./src/local.js";
import { viaMember } from "./src/member.js";
import { viaNamed } from "./src/named.js";

for (const [label, call] of Object.entries({
  member: viaMember,
  named: viaNamed,
  aliased: viaAliased,
  localNamed: viaLocalNamed,
  localMember: viaLocalMember,
})) {
  const result = await new Promise(call);
  console.log(label, typeof result === "string" ? "modernizr" : "project");
}
