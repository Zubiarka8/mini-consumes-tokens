<script setup lang="ts">
import { cardError, nameError, validateAddress } from "#shared/validation";

definePageMeta({ middleware: "auth" });
const { formatPrice } = usePrice();
const { refresh: refreshSession } = useSession();
const { data, refresh } = await useFetch("/api/account");
const name = ref(data.value?.user.name ?? "");
const address = reactive({
  line1: "",
  city: "",
  postal_code: "",
  country: "ES",
  is_default: false,
});
const card = ref("");
const message = ref("");
const profile = useFormErrors();
const membership = useFormErrors();
const addressForm = useFormErrors();

// Each form checks the shared rules first, then shows the server's field errors
// (or its message) on itself.
async function run(
  form: ReturnType<typeof useFormErrors>,
  problems: Record<string, string>,
  action: () => Promise<unknown>,
  success: string,
) {
  message.value = "";
  if (!form.check(problems)) return false;
  try {
    await action();
    message.value = success;
    await Promise.all([refresh(), refreshSession()]);
    return true;
  } catch (error) {
    form.fail(error);
    return false;
  }
}
async function addAddress() {
  if (
    await run(
      addressForm,
      validateAddress(address),
      () => $fetch("/api/account/addresses", { method: "POST", body: address }),
      "Address added",
    )
  ) {
    Object.assign(address, { line1: "", city: "", postal_code: "" });
  }
}
</script>

<template>
  <h1>Your account</h1>
  <div
    v-if="message"
    class="alert alert-success"
    role="status"
  >
    {{ message }}
  </div>
  <div
    v-if="data"
    class="row g-4"
  >
    <section
      class="col-12 col-lg-6"
      aria-labelledby="profile"
    >
      <h2
        id="profile"
        class="h4"
      >
        Profile
      </h2>
      <p class="mb-2">{{ data.user.email }}</p>
      <div
        v-if="profile.summary.value"
        class="alert alert-danger"
        role="alert"
      >
        {{ profile.summary.value }}
      </div>
      <form
        class="d-flex flex-wrap gap-2 align-items-start"
        novalidate
        @submit.prevent="
          run(
            profile,
            nameError(name) ? { name: nameError(name) } : {},
            () =>
              $fetch('/api/account/profile', {
                method: 'POST',
                body: { name },
              }),
            'Profile saved',
          )
        "
      >
        <div class="flex-grow-1">
          <label
            class="form-label"
            for="name"
          >
            Name
          </label>
          <input
            v-model="name"
            v-bind="profile.field('name')"
            class="form-control"
            autocomplete="name"
          />
          <FieldError
            id="name"
            :message="profile.errors.name"
          />
        </div>
        <button
          class="btn btn-primary align-self-end"
          type="submit"
        >
          Save
        </button>
      </form>
      <h2 class="h4 mt-4">Membership</h2>
      <p v-if="data.plan">
        You are on
        <strong>{{ data.plan.name }}</strong>
        : {{ data.plan.discount_percent }}% off
        <template v-if="data.plan.free_shipping">and free shipping</template>
        .
      </p>
      <form
        v-else
        class="vstack gap-2"
        novalidate
        @submit.prevent
      >
        <p class="mb-0">
          Members get a discount, members-only products and coupons.
        </p>
        <div
          v-if="membership.summary.value"
          class="alert alert-danger"
          role="alert"
        >
          {{ membership.summary.value }}
        </div>
        <div>
          <label
            class="form-label"
            for="card"
          >
            Card number (simulated)
          </label>
          <input
            v-model="card"
            v-bind="membership.field('card', 'card-help')"
            class="form-control"
            inputmode="numeric"
            autocomplete="cc-number"
            placeholder="4242 4242 4242 4242"
          />
          <div
            id="card-help"
            class="form-text"
          >
            12 to 19 digits; a number ending in 0002 is declined.
          </div>
          <FieldError
            id="card"
            :message="membership.errors.card"
          />
        </div>
        <div class="d-flex flex-wrap gap-2">
          <button
            v-for="plan in data.plans"
            :key="plan.code"
            class="btn btn-outline-primary"
            type="button"
            @click="
              run(
                membership,
                cardError(card) ? { card: cardError(card) } : {},
                () =>
                  $fetch('/api/membership', {
                    method: 'POST',
                    body: { plan: plan.code, card },
                  }),
                `Welcome to ${plan.name}`,
              )
            "
          >
            Join {{ plan.name }} ·
            {{ formatPrice(plan.monthly_fee_cents) }}/month ·
            {{ plan.discount_percent }}% off{{
              plan.free_shipping ? ", free shipping" : ""
            }}
          </button>
        </div>
      </form>
    </section>
    <section
      class="col-12 col-lg-6"
      aria-labelledby="addresses"
    >
      <h2
        id="addresses"
        class="h4"
      >
        Addresses
      </h2>
      <p
        v-if="!data.addresses.length"
        class="text-body-secondary"
      >
        No addresses yet. Add one to check out.
      </p>
      <ul class="list-group mb-3">
        <li
          v-for="item in data.addresses"
          :key="item.id"
          class="list-group-item d-flex flex-wrap justify-content-between gap-2 align-items-center"
        >
          <span>
            {{ item.line1 }}, {{ item.postal_code }} {{ item.city }},
            {{ item.country }}
          </span>
          <span
            v-if="item.is_default"
            class="badge text-bg-success"
          >
            Default
          </span>
          <button
            v-else
            class="btn btn-sm btn-outline-secondary"
            type="button"
            @click="
              run(
                addressForm,
                {},
                () =>
                  $fetch(`/api/account/addresses/${item.id}/default`, {
                    method: 'POST',
                  }),
                'Default address changed',
              )
            "
          >
            Make default
          </button>
        </li>
      </ul>
      <div
        v-if="addressForm.summary.value"
        class="alert alert-danger"
        role="alert"
      >
        {{ addressForm.summary.value }}
      </div>
      <form
        class="row g-2"
        novalidate
        @submit.prevent="addAddress"
      >
        <div class="col-12">
          <label
            class="form-label"
            for="line1"
          >
            Street
          </label>
          <input
            v-model="address.line1"
            v-bind="addressForm.field('line1')"
            class="form-control"
            autocomplete="address-line1"
          />
          <FieldError
            id="line1"
            :message="addressForm.errors.line1"
          />
        </div>
        <div class="col-12 col-sm-6">
          <label
            class="form-label"
            for="city"
          >
            City
          </label>
          <input
            v-model="address.city"
            v-bind="addressForm.field('city')"
            class="form-control"
            autocomplete="address-level2"
          />
          <FieldError
            id="city"
            :message="addressForm.errors.city"
          />
        </div>
        <div class="col-6 col-sm-3">
          <label
            class="form-label"
            for="postal_code"
          >
            Postal code
          </label>
          <input
            v-model="address.postal_code"
            v-bind="addressForm.field('postal_code')"
            class="form-control"
            autocomplete="postal-code"
          />
          <FieldError
            id="postal_code"
            :message="addressForm.errors.postal_code"
          />
        </div>
        <div class="col-6 col-sm-3">
          <label
            class="form-label"
            for="country"
          >
            Country
          </label>
          <input
            v-model="address.country"
            v-bind="addressForm.field('country')"
            class="form-control"
            autocomplete="country"
          />
          <FieldError
            id="country"
            :message="addressForm.errors.country"
          />
        </div>
        <div class="col-12 form-check ms-1">
          <input
            id="default"
            v-model="address.is_default"
            class="form-check-input"
            type="checkbox"
          />
          <label
            class="form-check-label"
            for="default"
          >
            Make default
          </label>
        </div>
        <div class="col-12">
          <button
            class="btn btn-primary"
            type="submit"
          >
            Add address
          </button>
        </div>
      </form>
    </section>
  </div>
</template>
