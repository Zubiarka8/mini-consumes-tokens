<script>
  import { page } from "$app/state";
  const titles = { 403: "Access denied", 404: "Page not found" };
</script>

<svelte:head><title>{page.status} · Fieldnote Supply</title></svelte:head>
<section
  class="panel mx-auto max-w-lg text-center"
  role="alert"
>
  <p class="text-sm text-muted-foreground">Error {page.status}</p>
  <h1>{titles[page.status] ?? "Something went wrong"}</h1>
  <p class="mt-2">{page.error?.message}</p>
  <a
    href="/"
    class="btn mt-4"
  >
    Back to the catalog
  </a>
</section>
