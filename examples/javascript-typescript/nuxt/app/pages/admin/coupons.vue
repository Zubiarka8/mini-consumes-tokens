<script setup lang="ts">
import { validateCoupon } from "#shared/validation";

definePageMeta({ middleware: "auth", roles: ["manager"] });
const { formatPrice } = usePrice();
const { data, refresh } = await useFetch("/api/admin/coupons");
const form = reactive<Record<string, string | number | boolean>>({
  code: "",
  kind: "percent",
  value: 10,
  min_subtotal_cents: 0,
  members_only: false,
  usage_limit: "",
  valid_from: "2026-12-01",
  valid_until: "2027-12-31",
});
const message = ref<{ kind: string; text: string } | null>(null);
const f = useFormErrors();
async function save() {
  message.value = null;
  if (!f.check(validateCoupon(form))) return;
  try {
    await $fetch("/api/admin/coupons", { method: "POST", body: form });
    message.value = {
      kind: "success",
      text: `Coupon ${String(form.code).toUpperCase()} saved`,
    };
    await refresh();
  } catch (problem) {
    f.fail(problem);
  }
}

async function run(action: () => Promise<unknown>, success: string) {
  try {
    await action();
    message.value = { kind: "success", text: success };
    await refresh();
  } catch (problem) {
    message.value = { kind: "danger", text: errorMessage(problem) };
  }
}
</script>

<template>
  <h1>Coupons</h1>
  <div
    v-if="message"
    :class="`alert alert-${message.kind}`"
    :role="message.kind === 'danger' ? 'alert' : 'status'"
  >
    {{ message.text }}
  </div>
  <div class="table-responsive mb-4">
    <table class="table align-middle">
      <thead>
        <tr>
          <th scope="col">Code</th>
          <th scope="col">Discount</th>
          <th scope="col">Rules</th>
          <th scope="col">Valid</th>
          <th scope="col">Used</th>
          <th scope="col">State</th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="coupon in data"
          :key="coupon.code"
        >
          <td class="fw-semibold">{{ coupon.code }}</td>
          <td>
            {{
              coupon.kind === "percent"
                ? `${coupon.value}%`
                : formatPrice(coupon.value)
            }}
          </td>
          <td class="small">
            min {{ formatPrice(coupon.min_subtotal_cents) }}
            <template v-if="coupon.members_only">· members only</template>
            · once per customer
          </td>
          <td class="small text-nowrap">
            {{ coupon.valid_from.slice(0, 10) }} →
            {{ coupon.valid_until.slice(0, 10) }}
          </td>
          <td>
            {{ coupon.used }}
            <template v-if="coupon.usage_limit">
              / {{ coupon.usage_limit }}
            </template>
          </td>
          <td>
            <button
              class="btn btn-sm"
              :class="
                coupon.active ? 'btn-outline-danger' : 'btn-outline-success'
              "
              type="button"
              @click="
                run(
                  () =>
                    $fetch(`/api/admin/coupons/${coupon.code}`, {
                      method: 'POST',
                      body: { active: !coupon.active },
                    }),
                  `${coupon.code} ${coupon.active ? 'disabled' : 'enabled'}`,
                )
              "
            >
              {{ coupon.active ? "Disable" : "Enable" }}
            </button>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
  <h2 class="h4">Create or update a coupon</h2>
  <div
    v-if="f.summary.value"
    class="alert alert-danger"
    role="alert"
  >
    {{ f.summary.value }}
  </div>
  <form
    class="row g-2"
    novalidate
    @submit.prevent="save"
  >
    <div class="col-12 col-md-4">
      <label
        class="form-label"
        for="code"
      >
        Code
      </label>
      <input
        v-model="form.code"
        v-bind="f.field('code')"
        class="form-control"
        autocapitalize="characters"
      />
      <FieldError
        id="code"
        :message="f.errors.code"
      />
    </div>
    <div class="col-6 col-md-4">
      <label
        class="form-label"
        for="kind"
      >
        Kind
      </label>
      <select
        v-model="form.kind"
        v-bind="f.field('kind')"
        class="form-select"
        @change="
          f.clear('kind');
          f.clear('value');
        "
      >
        <option value="percent">Percent</option>
        <option value="fixed">Fixed (cents)</option>
      </select>
      <FieldError
        id="kind"
        :message="f.errors.kind"
      />
    </div>
    <div class="col-6 col-md-4">
      <label
        class="form-label"
        for="value"
      >
        Value
      </label>
      <input
        v-model="form.value"
        v-bind="f.field('value')"
        class="form-control"
        type="number"
        inputmode="numeric"
        min="1"
      />
      <FieldError
        id="value"
        :message="f.errors.value"
      />
    </div>
    <div class="col-6 col-md-4">
      <label
        class="form-label"
        for="min_subtotal_cents"
      >
        Minimum subtotal (cents)
      </label>
      <input
        v-model="form.min_subtotal_cents"
        v-bind="f.field('min_subtotal_cents')"
        class="form-control"
        type="number"
        inputmode="numeric"
        min="0"
      />
      <FieldError
        id="min_subtotal_cents"
        :message="f.errors.min_subtotal_cents"
      />
    </div>
    <div class="col-6 col-md-4">
      <label
        class="form-label"
        for="usage_limit"
      >
        Usage limit
      </label>
      <input
        v-model="form.usage_limit"
        v-bind="f.field('usage_limit')"
        class="form-control"
        type="number"
        inputmode="numeric"
        min="1"
        placeholder="Unlimited"
      />
      <FieldError
        id="usage_limit"
        :message="f.errors.usage_limit"
      />
    </div>
    <div class="col-6 col-md-2">
      <label
        class="form-label"
        for="valid_from"
      >
        Valid from
      </label>
      <input
        v-model="form.valid_from"
        v-bind="f.field('valid_from')"
        class="form-control"
        type="date"
        @change="
          f.clear('valid_from');
          f.clear('valid_until');
        "
      />
      <FieldError
        id="valid_from"
        :message="f.errors.valid_from"
      />
    </div>
    <div class="col-6 col-md-2">
      <label
        class="form-label"
        for="valid_until"
      >
        Valid until
      </label>
      <input
        v-model="form.valid_until"
        v-bind="f.field('valid_until')"
        class="form-control"
        type="date"
        @change="f.clear('valid_until')"
      />
      <FieldError
        id="valid_until"
        :message="f.errors.valid_until"
      />
    </div>
    <div class="col-12 form-check ms-1">
      <input
        id="members"
        v-model="form.members_only"
        class="form-check-input"
        type="checkbox"
      />
      <label
        class="form-check-label"
        for="members"
      >
        Members only
      </label>
    </div>
    <div class="col-12">
      <button
        class="btn btn-primary"
        type="submit"
      >
        Save coupon
      </button>
    </div>
  </form>
</template>
