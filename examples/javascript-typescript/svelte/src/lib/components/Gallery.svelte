<script>
  let { photos, name } = $props();
  let index = $state(0);
  const current = $derived(photos[index]);
  const step = (delta) =>
    (index = (index + delta + photos.length) % photos.length);
</script>

<figure class="space-y-3">
  <img
    src={current.src}
    alt={current.alt}
    width="720"
    height="540"
    class="aspect-[4/3] w-full rounded-lg border border-border bg-muted object-cover"
  />
  {#if photos.length > 1}
    <figcaption
      class="flex items-center justify-between text-sm text-muted-foreground"
    >
      <button
        type="button"
        class="btn-ghost"
        onclick={() => step(-1)}
        aria-label="Previous photo of {name}"
      >
        ‹ Prev
      </button>
      <span aria-live="polite">Photo {index + 1} of {photos.length}</span>
      <button
        type="button"
        class="btn-ghost"
        onclick={() => step(1)}
        aria-label="Next photo of {name}"
      >
        Next ›
      </button>
    </figcaption>
    <div class="flex gap-2">
      {#each photos as photo, i (photo.src)}
        <button
          type="button"
          onclick={() => (index = i)}
          aria-label="Show photo {i + 1}"
          aria-current={i === index}
          class="overflow-hidden rounded-md border-2 {i === index
            ? 'border-primary'
            : 'border-transparent'}"
        >
          <img
            src={photo.src}
            alt=""
            width="96"
            height="72"
            class="h-16 w-20 object-cover"
          />
        </button>
      {/each}
    </div>
  {/if}
</figure>
