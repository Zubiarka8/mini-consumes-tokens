declare namespace App {
  interface Locals {
    user: import("./lib/types.ts").User | null;
    cartToken: string | null;
  }
}
