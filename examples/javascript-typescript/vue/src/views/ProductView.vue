<script setup>
import { ref } from "vue";
import { formatMoney } from "../../shared/money.js";
import { quantityError, wholeNumber } from "../../shared/validation.js";
import { api, onField, rejectIfInvalid } from "../api/client.js";
import FormField from "../components/FormField.vue";
import FavoriteButton from "../components/FavoriteButton.vue";
import ProductGallery from "../components/ProductGallery.vue";
import StatusMessage from "../components/StatusMessage.vue";
import { useAction, useResource } from "../composables/useResource.js";
import { useCartStore } from "../stores/cart.js";

const props = defineProps({ slug: { type: String, required: true } });
const cart = useCartStore();
const quantity = ref("1");
const {
  data: product,
  error,
  loading,
} = useResource(
  () => api(`/products/${props.slug}`),
  () => props.slug,
);
const adding = useAction(() => {
  rejectIfInvalid(
    quantityError(quantity.value)
      ? { quantity: quantityError(quantity.value) }
      : {},
  );
  return cart
    .add(props.slug, wholeNumber(quantity.value))
    .catch(onField("quantity", 409));
});
</script>

<template>
  <StatusMessage
    :loading="loading"
    :error="error"
  />
  <article
    v-if="product"
    class="product"
  >
    <ProductGallery :images="product.images" />
    <div>
      <p class="text-body-secondary">{{ product.category }}</p>
      <h1>{{ product.name }}</h1>
      <p class="price">{{ formatMoney(product.price_cents) }}</p>
      <p>{{ product.description }}</p>
      <p
        v-if="product.members_only"
        class="badge rounded-pill text-bg-secondary"
      >
        Members only —
        <RouterLink :to="{ name: 'membership' }">see plans</RouterLink>
      </p>
      <p>{{ product.stock ? `${product.stock} in stock` : "Out of stock" }}</p>
      <form
        v-if="product.stock"
        class="actions"
        novalidate
        @submit.prevent="adding.run()"
      >
        <FormField
          id="product-quantity"
          v-model="quantity"
          label="Quantity"
          type="number"
          min="1"
          :max="product.stock"
          inputmode="numeric"
          :error="adding.fieldErrors.value.quantity"
          @edit="adding.clearField('quantity')"
        />
        <button
          type="submit"
          :disabled="adding.busy.value"
          class="btn btn-primary"
        >
          Add to cart
        </button>
      </form>
      <p
        v-if="adding.message.value"
        class="status ok"
        role="status"
      >
        {{ adding.message.value }}
      </p>
      <p
        v-if="adding.error.value"
        class="status text-danger"
        role="alert"
      >
        {{ adding.error.value }}
      </p>
      <FavoriteButton
        :slug="product.slug"
        :favorite="product.favorite"
      />
    </div>
  </article>
</template>
