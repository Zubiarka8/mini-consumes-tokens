<script setup>
import { formatMoney } from "../../shared/money.js";
import FavoriteButton from "./FavoriteButton.vue";
import ProductImage from "./ProductImage.vue";

defineProps({ product: { type: Object, required: true } });
defineEmits(["favorite-change"]);
</script>

<template>
  <article class="card h-100">
    <RouterLink
      class="text-reset text-decoration-none"
      :to="{ name: 'product', params: { slug: product.slug } }"
    >
      <ProductImage
        class="card-img-top"
        :image="product.images[0]"
      />
      <h3 class="card-title h5 px-3 pt-3 mb-1">{{ product.name }}</h3>
    </RouterLink>
    <div class="card-body d-flex flex-column pt-0">
      <p class="fw-semibold mb-2">{{ formatMoney(product.price_cents) }}</p>
      <p class="card-text text-body-secondary">{{ product.description }}</p>
      <p>
        <span
          v-if="product.members_only"
          class="badge rounded-pill text-bg-info"
        >
          Members only
        </span>
        <span
          v-if="!product.stock"
          class="badge rounded-pill text-bg-danger"
        >
          Out of stock
        </span>
      </p>
      <div class="mt-auto">
        <FavoriteButton
          :slug="product.slug"
          :favorite="product.favorite"
          @change="$emit('favorite-change', product.slug, $event)"
        />
      </div>
    </div>
  </article>
</template>
