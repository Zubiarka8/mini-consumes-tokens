// Typed boundary between hooks and routes.
declare global {
  namespace App {
    interface Locals {
      db: import("node:sqlite").DatabaseSync;
      user: import("./lib/server/accounts.js").User | null;
    }
    interface Error {
      message: string;
    }
  }
}

export {};
