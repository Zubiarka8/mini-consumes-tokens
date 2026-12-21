<script setup lang="ts">
const props = defineProps<{
  product: {
    id: number;
    slug: string;
    name: string;
    description: string;
    price_cents: number;
    stock: number;
    members_only: number;
    image: string | null;
    image_alt: string | null;
  };
  favorite: boolean;
}>();
const { formatPrice } = usePrice();
const { add } = useCart();
</script>

<template>
  <article class="card h-100">
    <NuxtLink :to="`/products/${product.slug}`">
      <img
        class="card-img-top product-photo"
        :src="product.image ?? '/placeholder.svg'"
        :alt="product.image_alt ?? `No photo yet for ${product.name}`"
        loading="lazy"
        width="480"
        height="360"
      />
    </NuxtLink>
    <div class="card-body d-flex flex-column gap-2">
      <h2 class="h5 card-title mb-0">
        <NuxtLink
          class="link-dark"
          :to="`/products/${product.slug}`"
        >
          {{ product.name }}
        </NuxtLink>
      </h2>
      <p class="fw-semibold mb-0">{{ formatPrice(product.price_cents) }}</p>
      <p class="card-text small text-body-secondary mb-0">
        {{ product.description }}
      </p>
      <div class="d-flex flex-wrap gap-1">
        <span
          v-if="product.members_only"
          class="badge text-bg-warning"
        >
          Members only
        </span>
        <span
          v-if="!product.stock"
          class="badge text-bg-secondary"
        >
          Out of stock
        </span>
      </div>
      <div class="mt-auto d-flex flex-wrap gap-2">
        <button
          class="btn btn-primary"
          type="button"
          :disabled="!product.stock"
          @click="add(props.product.id, 1, product.name)"
        >
          Add to cart
        </button>
        <FavoriteButton
          :product-id="product.id"
          :favorite="favorite"
        />
      </div>
    </div>
  </article>
</template>
