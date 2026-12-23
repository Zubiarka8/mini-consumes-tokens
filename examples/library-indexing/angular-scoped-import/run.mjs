// Prints which `signal` each file ran: Angular's or the project's.
import { isSignal } from "@angular/core";
import { viaLocal } from "./src/local.js";
import { viaScoped } from "./src/scoped.js";

console.log("scoped", isSignal(viaScoped(1)) ? "@angular/core" : "project");
console.log("local", viaLocal(1).local === 1 ? "project" : "@angular/core");
