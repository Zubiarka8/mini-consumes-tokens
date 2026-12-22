<script>
  import "../app.css";
  import { page } from "$app/state";
  import { feedback } from "#lib/feedback.svelte.js";
  import { popIn } from "#lib/motion.js";

  let { data, children } = $props();
  let menuOpen = $state(false);
  const staff = $derived(["support", "manager"].includes(data.user?.role));
  const links = $derived([
    { href: "/", label: "Catalog" },
    { href: "/membership", label: "Membership" },
    ...(data.user
      ? [
          { href: "/favorites", label: "Favorites" },
          { href: "/orders", label: "Orders" },
          { href: "/account", label: "Account" },
        ]
      : []),
    ...(staff ? [{ href: "/admin", label: "Admin" }] : []),
  ]);
</script>

<a
  href="#main"
  class="sr-only focus:not-sr-only focus:absolute focus:left-4 focus:top-4
    focus:z-50 focus:rounded focus:bg-card focus:p-2"
>
  Skip to content
</a>
<header class="border-b border-border bg-card">
  <div class="mx-auto flex max-w-6xl flex-wrap items-center gap-4 px-4 py-3">
    <a
      href="/"
      class="text-lg font-semibold text-foreground no-underline"
    >
      Fieldnote Supply
    </a>
    <button
      type="button"
      class="btn-ghost ml-auto md:hidden"
      aria-expanded={menuOpen}
      aria-controls="site-nav"
      onclick={() => (menuOpen = !menuOpen)}
    >
      Menu
    </button>
    <nav
      id="site-nav"
      aria-label="Main"
      class="{menuOpen ? 'flex' : 'hidden'}
        w-full flex-col gap-1 md:ml-6 md:flex md:w-auto
        md:flex-1 md:flex-row md:items-center md:gap-4"
    >
      {#each links as link (link.href)}
        <a
          href={link.href}
          onclick={() => (menuOpen = false)}
          aria-current={page.url.pathname === link.href ? "page" : undefined}
          class="rounded px-2 py-1 text-sm text-foreground
            aria-[current=page]:bg-muted aria-[current=page]:font-semibold"
        >
          {link.label}
        </a>
      {/each}
      <span class="flex flex-wrap items-center gap-2 md:ml-auto">
        <a
          href="/cart"
          class="btn-ghost"
        >
          Cart <span
            class="rounded-full bg-primary px-2 text-xs text-primary-foreground"
            aria-label="{data.cartCount} items"
          >
            {data.cartCount}
          </span>
        </a>
        {#if data.user}
          <form
            method="POST"
            action="/logout"
          >
            <button class="btn-ghost">
              Log out {data.user.name.split(" ")[0]}
            </button>
          </form>
        {:else}
          <a
            href="/login"
            class="btn-ghost"
          >
            Log in
          </a>
          <a
            href="/register"
            class="btn"
          >
            Register
          </a>
        {/if}
      </span>
    </nav>
  </div>
</header>

<main
  id="main"
  class="mx-auto max-w-6xl px-4 py-8"
>
  {@render children()}
</main>

<div
  role="status"
  aria-live="polite"
  class="pointer-events-none fixed inset-x-0 bottom-4 flex justify-center px-4"
>
  {#if feedback.message}
    <p
      use:popIn
      class="pointer-events-auto rounded-md px-4 py-2 text-sm shadow-lg {feedback.tone ===
      'error'
        ? 'bg-destructive text-white'
        : 'bg-foreground text-background'}"
    >
      {feedback.message}
    </p>
  {/if}
</div>

<footer
  class="mx-auto max-w-6xl border-t border-border px-4 py-6 text-sm text-muted-foreground"
>
  A fictional shop for indexing tests. Payments, shipping and email are
  simulated. <a href="/photos/CREDITS.md">Photo credits</a>
</footer>
