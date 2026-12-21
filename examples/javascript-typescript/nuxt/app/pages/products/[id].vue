<script setup lang="ts">
import { quantityError } from "#shared/validation";

const route = useRoute();
const { formatPrice } = usePrice();
const { add, notice } = useCart();
const { data, error } = await useFetch(`/api/products/${route.params.id}`);
if (error.value)
  throw createError({
    status: error.value.status ?? 404,
    statusText: "Not found",
    message: "This product does not exist",
    fatal: true,
  });
const quantity = ref<number | string>(1);
const f = useFormErrors();
async function addToCart(product: { id: number; name: string; stock: number }) {
  const invalid = quantityError(quantity.value, { max: product.stock });
  if (!f.check(invalid ? { quantity: invalid } : {})) return;
  const failure = await add(product.id, Number(quantity.value), product.name);
  if (failure) {
    notice.value = null; // the form shows it on the field instead
    f.fail(failure);
  }
}
const images = computed(() => data.value?.product.images ?? []);
const index = computed(
  () =>
    Math.min(
      Math.max(Number(route.query.image ?? 1), 1),
      Math.max(images.value.length, 1),
    ) - 1,
);
const image = computed(() => images.value[index.value]);
useHead({ title: () => data.value?.product.name ?? "Product" });
</script>

<template>
  <div
    v-if="data"
    class="row g-4"
  >
    <div class="col-12 col-lg-6">
      <figure class="mb-0">
        <img
          class="product-photo rounded"
          :src="image?.path ?? '/placeholder.svg'"
          :alt="image?.alt_text ?? `No photo yet for ${data.product.name}`"
          width="720"
          height="540"
        />
        <figcaption
          v-if="image"
          class="small text-body-secondary mt-1"
        >
          Photo: {{ image.credit }} (Wikimedia Commons)
        </figcaption>
      </figure>
      <nav
        v-if="images.length > 1"
        class="mt-2"
        aria-label="Photos"
      >
        <ul class="pagination">
          <li
            v-for="(item, position) in images"
            :key="item.path"
            class="page-item"
            :class="{ active: position === index }"
          >
            <NuxtLink
              class="page-link"
              :to="{ query: { image: position + 1 } }"
              :aria-label="`Photo ${position + 1}: ${item.alt_text}`"
            >
              {{ position + 1 }}
            </NuxtLink>
          </li>
        </ul>
      </nav>
    </div>
    <div class="col-12 col-lg-6">
      <p class="text-body-secondary mb-1">{{ data.product.category }}</p>
      <h1>{{ data.product.name }}</h1>
      <p class="fs-4 fw-semibold">
        {{ formatPrice(data.product.price_cents) }}
      </p>
      <p class="readable">{{ data.product.description }}</p>
      <p>
        <span
          v-if="data.product.members_only"
          class="badge text-bg-warning me-1"
        >
          Members only
        </span>
        <span :class="data.product.stock ? 'text-success' : 'text-danger'">
          {{
            data.product.stock
              ? `${data.product.stock} in stock`
              : "Out of stock"
          }}
        </span>
      </p>
      <div
        v-if="f.summary.value"
        class="alert alert-danger"
        role="alert"
      >
        {{ f.summary.value }}
      </div>
      <form
        class="d-flex flex-wrap gap-2 align-items-start"
        novalidate
        @submit.prevent="addToCart(data.product)"
      >
        <div>
          <label
            class="form-label"
            for="quantity"
          >
            Quantity
          </label>
          <input
            v-model="quantity"
            v-bind="f.field('quantity')"
            class="form-control"
            type="number"
            inputmode="numeric"
            min="1"
            :max="data.product.stock || 1"
            style="width: 7rem"
          />
          <FieldError
            id="quantity"
            :message="f.errors.quantity"
          />
        </div>
        <button
          class="btn btn-primary align-self-end"
          type="submit"
          :disabled="!data.product.stock"
        >
          Add to cart
        </button>
        <FavoriteButton
          :product-id="data.product.id"
          :favorite="data.favorite"
        />
      </form>
    </div>
  </div>
</template>
