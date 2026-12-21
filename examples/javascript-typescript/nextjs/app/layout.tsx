import type { Metadata, Viewport } from "next";
import Link from "next/link";
import type { ReactNode } from "react";
import { logoutAction } from "./actions.ts";
import { isStaff } from "../lib/auth.ts";
import { cartCount } from "../lib/cart.ts";
import { getDb } from "../lib/db.ts";
import { currentCartId, currentUser } from "../lib/session.ts";
import "./globals.css";

export const metadata: Metadata = {
  title: { default: "Northwind Supply", template: "%s · Northwind Supply" },
  description: "A fictional local shop for the MCT Next.js example.",
};
export const viewport: Viewport = { width: "device-width", initialScale: 1 };

export default async function RootLayout({
  children,
}: {
  children: ReactNode;
}) {
  const user = await currentUser();
  const items = cartCount(getDb(), await currentCartId());
  const links: [string, string][] = [
    ["/products", "Catalog"],
    ["/favorites", "Favorites"],
    ["/orders", "Orders"],
    ["/account", "Account"],
  ];
  if (isStaff(user)) links.push(["/admin", "Admin"]);
  const nav = (
    <>
      {links.map(([href, label]) => (
        <Link
          key={href}
          href={href}
          className="rounded px-3 py-3 hover:bg-stone-100 md:py-2"
        >
          {label}
        </Link>
      ))}
      <Link
        href="/cart"
        className="rounded px-3 py-3 hover:bg-stone-100 md:py-2"
      >
        Cart{" "}
        <span
          className="badge"
          aria-label={`${items} items`}
        >
          {items}
        </span>
      </Link>
      {user ? (
        <form action={logoutAction}>
          <button className="btn w-full md:w-auto">Sign out</button>
        </form>
      ) : (
        <Link
          href="/login"
          className="btn btn-primary"
        >
          Sign in
        </Link>
      )}
    </>
  );
  return (
    <html lang="en">
      <body
        className="min-h-screen bg-stone-50 text-stone-900 antialiased
          [&_:focus-visible]:outline-emerald-700"
      >
        <a
          href="#main"
          className="sr-only focus:not-sr-only focus:absolute focus:m-2
            focus:rounded focus:bg-white focus:p-2"
        >
          Skip to content
        </a>
        <header className="border-b border-stone-200 bg-white">
          <div
            className="mx-auto flex max-w-6xl flex-wrap items-center justify-
              between gap-2 px-4 py-2"
          >
            <Link
              href="/"
              className="py-2 text-lg font-semibold tracking-tight"
            >
              Northwind Supply
            </Link>
            <nav
              aria-label="Main"
              className="hidden items-center gap-1 text-sm md:flex"
            >
              {nav}
            </nav>
            <details className="w-full md:hidden [&[open]>summary]:bg-stone-100">
              <summary className="btn ml-auto w-fit cursor-pointer list-none">
                Menu{user ? ` · ${user.name.split(" ")[0]}` : ""}
              </summary>
              <nav
                aria-label="Main (mobile)"
                className="mt-2 flex flex-col gap-1 pb-2 text-base"
              >
                {nav}
              </nav>
            </details>
          </div>
        </header>
        <main
          id="main"
          className="mx-auto max-w-6xl px-4 py-6 sm:py-8"
        >
          {children}
        </main>
        <footer className="mx-auto max-w-6xl px-4 pb-8 text-sm text-stone-600">
          Fictional shop: payments, shipping and email are simulated locally.
          Product photos from Wikimedia Commons, see{" "}
          <a
            className="link"
            href="/photos/CREDITS.md"
          >
            photo credits
          </a>
          .
        </footer>
      </body>
    </html>
  );
}
