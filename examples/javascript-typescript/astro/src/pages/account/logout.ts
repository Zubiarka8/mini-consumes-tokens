import type { APIRoute } from "astro";
import { endSession } from "../../lib/accounts.ts";
import { db } from "../../lib/runtime.ts";

export const POST: APIRoute = ({ cookies, redirect }) => {
  const token = cookies.get("session")?.value;
  if (token) endSession(db, token);
  cookies.delete("session", { path: "/" });
  return redirect("/", 303);
};
