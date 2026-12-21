<script setup lang="ts">
import { cardError, couponCodeError } from "#shared/validation";

definePageMeta({ middleware: "auth" });
const coupon = ref("");
const applied = ref("");
const { data, error } = await useFetch("/api/checkout/quote", {
  query: { coupon: applied },
});
const form = reactive({ addressId: 0, card: "" });
// One key per rendered form: a double submit or retry returns the first order.
const key = ref("");
onMounted(() => {
  key.value = crypto.randomUUID();
});
watchEffect(() => {
  form.addressId ||=
    data.value?.addresses.find((item) => item.is_default)?.id ?? 0;
});
const busy = ref(false);
const f = useFormErrors();
const couponForm = useFormErrors();

async function applyCoupon() {
  const invalid = couponCodeError(coupon.value);
  if (!couponForm.check(invalid ? { coupon: invalid } : {})) return;
  const code = coupon.value.trim();
  // Checked apart from the page quote: Nuxt resets useFetch data on error, so a
  // rejected code there would blank the checkout.
  try {
    await $fetch("/api/checkout/quote", { query: { coupon: code } });
  } catch (problem) {
    couponForm.fail(problem);
    return;
  }
  applied.value = code;
}

async function place() {
  const problems: Record<string, string> = {};
  if (!form.addressId) problems.addressId = "Choose a shipping address.";
  if (cardError(form.card)) problems.card = cardError(form.card);
  if (!f.check(problems)) return;
  busy.value = true;
  try {
    const order = await $fetch<{ id: number }>("/api/checkout", {
      method: "POST",
      body: { ...form, coupon: applied.value, idempotencyKey: key.value },
    });
    await navigateTo(`/orders/${order.id}?placed=1`);
  } catch (problem) {
    f.fail(problem);
    busy.value = false;
  }
}
</script>

<template>
  <h1>Checkout</h1>
  <div
    v-if="error"
    class="alert alert-danger"
    role="alert"
  >
    {{ errorMessage(error) }}
    <button
      v-if="applied"
      class="btn btn-sm btn-outline-danger ms-2"
      type="button"
      @click="
        applied = '';
        coupon = '';
      "
    >
      Remove coupon
    </button>
  </div>
  <div
    v-if="f.summary.value"
    class="alert alert-danger"
    role="alert"
  >
    {{ f.summary.value }}
  </div>
  <p
    v-if="data && !data.lines.length"
    class="alert alert-info"
    role="status"
  >
    Your cart is empty.
    <NuxtLink to="/">Browse the catalog</NuxtLink>
    .
  </p>
  <div
    v-else-if="data"
    class="row g-4"
  >
    <form
      class="col-12 col-lg-7 vstack gap-3"
      novalidate
      @submit.prevent="place"
    >
      <fieldset
        :aria-describedby="f.errors.addressId ? 'addressId-error' : undefined"
      >
        <legend class="h5">Ship to</legend>
        <p v-if="!data.addresses.length">
          No address yet.
          <NuxtLink to="/account">Add one in your account</NuxtLink>
          .
        </p>
        <div
          v-for="(item, position) in data.addresses"
          :key="item.id"
          class="form-check"
        >
          <input
            :id="position ? `address-${item.id}` : 'addressId'"
            v-model="form.addressId"
            class="form-check-input"
            :class="{ 'is-invalid': f.errors.addressId }"
            type="radio"
            name="address"
            :value="item.id"
            :aria-invalid="f.errors.addressId ? 'true' : 'false'"
            @change="f.clear('addressId')"
          />
          <label
            class="form-check-label"
            :for="position ? `address-${item.id}` : 'addressId'"
          >
            {{ item.line1 }}, {{ item.postal_code }} {{ item.city }}
          </label>
        </div>
        <FieldError
          id="addressId"
          :message="f.errors.addressId"
        />
      </fieldset>
      <div>
        <label
          class="form-label"
          for="card"
        >
          Card number (simulated)
        </label>
        <input
          v-model="form.card"
          v-bind="f.field('card', 'card-help')"
          class="form-control"
          inputmode="numeric"
          autocomplete="cc-number"
          placeholder="4242 4242 4242 4242"
        />
        <div
          id="card-help"
          class="form-text"
        >
          Any 12–19 digits work; a number ending in 0002 is declined.
        </div>
        <FieldError
          id="card"
          :message="f.errors.card"
        />
      </div>
      <button
        class="btn btn-primary btn-lg"
        type="submit"
        :disabled="busy || !key || !data.addresses.length"
      >
        Place order
      </button>
    </form>
    <aside
      class="col-12 col-lg-5"
      aria-labelledby="summary"
    >
      <div class="card card-body">
        <h2
          id="summary"
          class="h5"
        >
          Order summary
        </h2>
        <ul class="list-unstyled small">
          <li
            v-for="line in data.lines"
            :key="line.product_id"
          >
            {{ line.quantity }} × {{ line.name }}
          </li>
        </ul>
        <OrderTotals :quote="data.quote" />
        <div
          v-if="couponForm.summary.value"
          class="alert alert-danger py-2 small"
          role="alert"
        >
          The coupon was not applied.
        </div>
        <form
          class="d-flex flex-wrap gap-2 align-items-start"
          novalidate
          @submit.prevent="applyCoupon"
        >
          <div class="flex-grow-1">
            <label
              class="visually-hidden"
              for="coupon"
            >
              Coupon code
            </label>
            <input
              v-model="coupon"
              v-bind="couponForm.field('coupon')"
              class="form-control"
              placeholder="Coupon code"
              autocapitalize="characters"
            />
            <FieldError
              id="coupon"
              :message="couponForm.errors.coupon"
            />
          </div>
          <button
            class="btn btn-outline-primary"
            type="submit"
          >
            Apply
          </button>
        </form>
        <p
          v-if="data.quote.coupon_code"
          class="text-success small mt-2 mb-0"
          role="status"
        >
          Coupon {{ data.quote.coupon_code }} applied.
        </p>
      </div>
    </aside>
  </div>
</template>
