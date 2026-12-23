// Prints which `toSignal` each file ran: Angular's or the project's.
import { isSignal } from "@angular/core";
import { of } from "rxjs";
import { viaLocal } from "./src/local.js";
import { viaScoped } from "./src/scoped.js";

const scoped = viaScoped(of(1));
console.log(
  "scoped",
  isSignal(scoped) && scoped() === 1 ? "@angular/core/rxjs-interop" : "project",
);
console.log(
  "local",
  viaLocal(1).local === 1 ? "project" : "@angular/core/rxjs-interop",
);
