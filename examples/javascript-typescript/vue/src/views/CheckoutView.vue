<script setup>
import { onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { formatMoney } from "../../shared/money.js";
import { cardNumberError } from "../../shared/validation.js";
import { api, rejectIfInvalid } from "../api/client.js";
import FormField from "../components/FormField.vue";
import StatusMessage from "../components/StatusMessage.vue";
import { useAction, useResource } from "../composables/useResource.js";
import { useCartStore } from "../stores/cart.js";

const router = useRouter();
const cart = useCartStore();
// One key per rendered form: a double submit or retry after a timeout returns the same order.
const idempotencyKey = crypto.randomUUID();
const addressId = ref(null);
const cardNumber = ref("4242 4242 4242 4242");
const {
  data: addresses,
  error,
  loading,
} = useResource(async () => {
  const list = await api("/addresses");
  addressId.value = list.find((address) => address.is_default)?.id ?? null;
  return list;
});
onMounted(() => cart.load());

const placing = useAction(async () => {
  rejectIfInvalid(
    cardNumberError(cardNumber.value)
      ? { card_number: cardNumberError(cardNumber.value) }
      : {},
  );
  const order = await api("/checkout", {
    method: "POST",
    body: {
      address_id: addressId.value,
      card_number: cardNumber.value,
      coupon: cart.coupon,
      idempotency_key: idempotencyKey,
    },
  });
  cart.coupon = "";
  await cart.load();
  router.push({ name: "order", params: { id: order.id } });
});
</script>

<template>
  <h1>Checkout</h1>
  <StatusMessage
    :loading="loading"
    :error="error"
  />
  <StatusMessage
    v-if="cart.summary && !cart.summary.lines.length"
    empty="Your cart is empty."
  />
  <form
    v-else-if="addresses"
    class="stack"
    novalidate
    @submit.prevent="placing.run()"
  >
    <fieldset>
      <legend>Ship to</legend>
      <p v-if="!addresses.length">
        Add an address in
        <RouterLink :to="{ name: 'account' }">your account</RouterLink>
        first.
      </p>
      <label
        v-for="address in addresses"
        :key="address.id"
        class="form-check"
      >
        <input
          v-model="addressId"
          type="radio"
          name="address"
          :value="address.id"
          required
          class="form-check-input"
        />
        {{ address.label }}: {{ address.line1 }}, {{ address.city }}
      </label>
    </fieldset>
    <FormField
      id="checkout-card"
      v-model="cardNumber"
      label="Card number"
      hint="Simulated: 16 digits, spaces allowed; 4000 0000 0000 0002 declines."
      inputmode="numeric"
      autocomplete="off"
      :error="placing.fieldErrors.value.card_number"
      @edit="placing.clearField('card_number')"
    />
    <p v-if="cart.summary">
      Total to pay:
      <strong>{{ formatMoney(cart.summary.total_cents) }}</strong>
      <span v-if="cart.summary.coupon">
        (coupon {{ cart.summary.coupon.code }})
      </span>
    </p>
    <p
      v-if="placing.error.value"
      class="alert alert-danger"
      role="alert"
    >
      {{ placing.error.value }}
    </p>
    <button
      type="submit"
      :disabled="placing.busy.value || !addressId"
      class="btn btn-primary"
    >
      {{ placing.busy.value ? "Placing order…" : "Place order" }}
    </button>
  </form>
</template>
