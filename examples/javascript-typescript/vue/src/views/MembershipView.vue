<script setup>
import { ref } from "vue";
import { formatMoney } from "../../shared/money.js";
import { cardNumberError } from "../../shared/validation.js";
import { api, rejectIfInvalid } from "../api/client.js";
import FormField from "../components/FormField.vue";
import StatusMessage from "../components/StatusMessage.vue";
import { useAction, useResource } from "../composables/useResource.js";
import { useCartStore } from "../stores/cart.js";
import { useSessionStore } from "../stores/session.js";

const session = useSessionStore();
const cart = useCartStore();
const cardNumber = ref("4242 4242 4242 4242");
const { data: plans, error, loading } = useResource(() => api("/plans"));
const join = useAction(async (plan) => {
  rejectIfInvalid(
    cardNumberError(cardNumber.value)
      ? { card_number: cardNumberError(cardNumber.value) }
      : {},
  );
  const membership = await api("/membership", {
    method: "POST",
    body: { plan: plan.code, card_number: cardNumber.value },
  });
  session.apply({ user: session.user, membership });
  await cart.load();
  return `Welcome to ${plan.name}!`;
});
</script>

<template>
  <h1>Membership</h1>
  <p v-if="session.membership">
    You are a
    <strong>{{ session.membership.name }}</strong>
    member.
  </p>
  <StatusMessage
    :loading="loading"
    :error="error"
  />
  <div
    v-if="session.user"
    class="narrow"
  >
    <FormField
      id="membership-card"
      v-model="cardNumber"
      label="Card number"
      hint="Simulated: 16 digits, spaces allowed."
      inputmode="numeric"
      autocomplete="off"
      :error="join.fieldErrors.value.card_number"
      @edit="join.clearField('card_number')"
    />
  </div>
  <p
    v-if="join.error.value"
    class="alert alert-danger"
    role="alert"
  >
    {{ join.error.value }}
  </p>
  <p
    v-if="join.message.value"
    class="status ok"
    role="status"
  >
    {{ join.message.value }}
  </p>
  <section
    v-if="plans"
    class="grid"
  >
    <article
      v-for="plan in plans"
      :key="plan.code"
      class="card card-body h-100"
    >
      <h2>{{ plan.name }}</h2>
      <p class="price">{{ formatMoney(plan.monthly_fee_cents) }} / month</p>
      <p>
        {{ plan.discount_percent }}% off every order{{
          plan.free_shipping ? ", free shipping" : ""
        }}, members-only products and coupons.
      </p>
      <button
        v-if="session.user"
        type="button"
        :disabled="join.busy.value"
        @click="join.run(plan)"
        class="btn btn-primary"
      >
        Join {{ plan.name }}
      </button>
      <RouterLink
        v-else
        :to="{ name: 'login', query: { next: '/membership' } }"
      >
        Log in to join
      </RouterLink>
    </article>
  </section>
</template>
