<script setup>
import { onMounted, ref } from "vue";
import { formatMoney } from "../../shared/money.js";
import {
  couponError,
  quantityError,
  wholeNumber,
} from "../../shared/validation.js";
import { ApiError, rejectIfInvalid } from "../api/client.js";
import FormField from "../components/FormField.vue";
import StatusMessage from "../components/StatusMessage.vue";
import { useAction } from "../composables/useResource.js";
import { useCartStore } from "../stores/cart.js";
import { useSessionStore } from "../stores/session.js";

const cart = useCartStore();
const session = useSessionStore();
const code = ref(cart.coupon);
const loading = useAction(() => cart.load());
// Line errors are keyed by product slug, so each quantity input carries its own message.
const change = useAction(async (slug, raw) => {
  const invalid = quantityError(raw, { min: 0 });
  rejectIfInvalid(invalid ? { [slug]: invalid } : {});
  await cart.update(slug, wholeNumber(raw)).catch((failure) => {
    throw new ApiError(failure.message, failure.status, {
      [slug]: failure.details.quantity ?? failure.message,
    });
  });
});
const coupon = useAction(async () => {
  rejectIfInvalid(
    couponError(code.value) ? { coupon: couponError(code.value) } : {},
  );
  await cart.applyCoupon(code.value);
  if (cart.summary.coupon_error)
    throw new ApiError("The coupon was not applied.", 400, {
      coupon: cart.summary.coupon_error,
    });
  return cart.summary.coupon
    ? `Coupon ${cart.summary.coupon.code} applied.`
    : "";
});
onMounted(() => loading.run());
</script>

<template>
  <h1>Your cart</h1>
  <StatusMessage
    :loading="loading.busy.value && !cart.summary"
    :error="loading.error.value"
  />
  <p
    v-if="change.error.value"
    class="alert alert-danger"
    role="alert"
  >
    {{ change.error.value }}
  </p>
  <template v-if="cart.summary">
    <StatusMessage
      v-if="!cart.summary.lines.length"
      empty="Your cart is empty."
    />
    <div
      v-else
      class="table-responsive"
    >
      <table class="table align-middle">
        <thead>
          <tr>
            <th scope="col">Product</th>
            <th scope="col">Price</th>
            <th scope="col">Quantity</th>
            <th scope="col"><span class="visually-hidden">Actions</span></th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="line in cart.summary.lines"
            :key="line.slug"
          >
            <td>
              <RouterLink
                :to="{ name: 'product', params: { slug: line.slug } }"
              >
                {{ line.name }}
              </RouterLink>
            </td>
            <td>{{ formatMoney(line.unit_price_cents) }}</td>
            <td>
              <input
                :id="`qty-${line.slug}`"
                :aria-label="`Quantity of ${line.name}`"
                type="number"
                inputmode="numeric"
                min="0"
                :max="line.stock"
                :value="line.quantity"
                class="form-control"
                :class="{ 'is-invalid': change.fieldErrors.value[line.slug] }"
                :aria-invalid="
                  change.fieldErrors.value[line.slug] ? 'true' : 'false'
                "
                :aria-describedby="
                  change.fieldErrors.value[line.slug]
                    ? `qty-${line.slug}-error`
                    : undefined
                "
                @input="change.clearField(line.slug)"
                @change="change.run(line.slug, $event.target.value)"
              />
              <div
                v-if="change.fieldErrors.value[line.slug]"
                :id="`qty-${line.slug}-error`"
                class="invalid-feedback d-block"
              >
                {{ change.fieldErrors.value[line.slug] }}
              </div>
            </td>
            <td>
              <button
                type="button"
                class="btn btn-link"
                @click="cart.remove(line.slug)"
              >
                Remove
              </button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
    <form
      v-if="cart.summary.lines.length"
      class="actions"
      novalidate
      @submit.prevent="coupon.run()"
    >
      <FormField
        id="coupon"
        v-model="code"
        label="Coupon"
        name="coupon"
        autocomplete="off"
        :error="
          coupon.fieldErrors.value.coupon ||
          (coupon.busy.value ? '' : (cart.summary.coupon_error ?? ''))
        "
        @edit="
          coupon.clearField('coupon');
          cart.summary.coupon_error = null;
        "
      />
      <button
        type="submit"
        class="btn btn-primary"
      >
        Apply
      </button>
    </form>
    <p
      v-if="coupon.error.value"
      class="alert alert-danger"
      role="alert"
    >
      {{ coupon.error.value }}
    </p>
    <p
      v-if="coupon.message.value"
      class="status ok"
      role="status"
    >
      {{ coupon.message.value }}
    </p>
    <dl
      v-if="cart.summary.lines.length"
      class="totals"
    >
      <dt>Subtotal</dt>
      <dd>{{ formatMoney(cart.summary.subtotal_cents) }}</dd>
      <template v-if="cart.summary.member_discount_cents">
        <dt>Member discount</dt>
        <dd>−{{ formatMoney(cart.summary.member_discount_cents) }}</dd>
      </template>
      <template v-if="cart.summary.coupon">
        <dt>Coupon {{ cart.summary.coupon.code }}</dt>
        <dd>−{{ formatMoney(cart.summary.coupon_discount_cents) }}</dd>
      </template>
      <dt>Shipping</dt>
      <dd>
        {{
          cart.summary.shipping_cents
            ? formatMoney(cart.summary.shipping_cents)
            : "Free"
        }}
      </dd>
      <dt>Total</dt>
      <dd>
        <strong>{{ formatMoney(cart.summary.total_cents) }}</strong>
      </dd>
    </dl>
    <p
      v-if="cart.summary.lines.length"
      class="actions"
    >
      <button
        type="button"
        class="btn btn-link"
        @click="cart.empty()"
      >
        Empty cart
      </button>
      <RouterLink
        v-if="session.user"
        class="btn btn-primary"
        :to="{ name: 'checkout' }"
      >
        Checkout
      </RouterLink>
      <RouterLink
        v-else
        class="btn btn-primary"
        :to="{ name: 'login', query: { next: '/checkout' } }"
      >
        Log in to check out
      </RouterLink>
    </p>
  </template>
</template>
