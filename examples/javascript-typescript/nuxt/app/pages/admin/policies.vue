<script setup lang="ts">
import { validatePolicy } from "#shared/validation";

definePageMeta({ middleware: "auth", roles: ["manager"] });
const { data, refresh } = await useFetch("/api/admin/policies");
const form = reactive<{
  window_days: number | string;
  restocking_fee_percent: number | string;
  summary: string;
  activate: boolean;
}>({
  window_days: 30,
  restocking_fee_percent: 10,
  summary: "",
  activate: false,
});
const message = ref<{ kind: string; text: string } | null>(null);
const f = useFormErrors();
async function create() {
  message.value = null;
  if (!f.check(validatePolicy(form))) return;
  try {
    await $fetch("/api/admin/policies", { method: "POST", body: form });
    message.value = { kind: "success", text: "Policy version created" };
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
  <h1>Return policies</h1>
  <p class="readable text-body-secondary">
    Policies are versioned. Each order keeps the version active when it was
    placed; activating a new one only affects new orders.
  </p>
  <div
    v-if="message"
    :class="`alert alert-${message.kind}`"
    :role="message.kind === 'danger' ? 'alert' : 'status'"
  >
    {{ message.text }}
  </div>
  <ul class="list-group mb-4">
    <li
      v-for="policy in data"
      :key="policy.id"
      class="list-group-item d-flex flex-wrap gap-2 justify-content-between align-items-center"
    >
      <span>
        <strong>v{{ policy.version }}</strong>
        · {{ policy.window_days }} days · {{ policy.restocking_fee_percent }}%
        fee · {{ policy.summary }}
      </span>
      <span
        v-if="policy.active"
        class="badge text-bg-success"
      >
        Active
      </span>
      <button
        v-else
        class="btn btn-sm btn-outline-primary"
        type="button"
        @click="
          run(
            () =>
              $fetch(`/api/admin/policies/${policy.id}/activate`, {
                method: 'POST',
              }),
            `Policy v${policy.version} is now active`,
          )
        "
      >
        Activate
      </button>
    </li>
  </ul>
  <h2 class="h4">New version</h2>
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
    @submit.prevent="create"
  >
    <div class="col-6 col-md-3">
      <label
        class="form-label"
        for="window_days"
      >
        Window (days)
      </label>
      <input
        v-model="form.window_days"
        v-bind="f.field('window_days')"
        class="form-control"
        type="number"
        inputmode="numeric"
        min="0"
        max="365"
      />
      <FieldError
        id="window_days"
        :message="f.errors.window_days"
      />
    </div>
    <div class="col-6 col-md-3">
      <label
        class="form-label"
        for="restocking_fee_percent"
      >
        Restocking fee (%)
      </label>
      <input
        v-model="form.restocking_fee_percent"
        v-bind="f.field('restocking_fee_percent')"
        class="form-control"
        type="number"
        inputmode="numeric"
        min="0"
        max="100"
      />
      <FieldError
        id="restocking_fee_percent"
        :message="f.errors.restocking_fee_percent"
      />
    </div>
    <div class="col-12">
      <label
        class="form-label"
        for="summary"
      >
        Customer summary
      </label>
      <input
        v-model="form.summary"
        v-bind="f.field('summary')"
        class="form-control"
      />
      <FieldError
        id="summary"
        :message="f.errors.summary"
      />
    </div>
    <div class="col-12 form-check ms-1">
      <input
        id="activate"
        v-model="form.activate"
        class="form-check-input"
        type="checkbox"
      />
      <label
        class="form-check-label"
        for="activate"
      >
        Activate now
      </label>
    </div>
    <div class="col-12">
      <button
        class="btn btn-primary"
        type="submit"
      >
        Create version
      </button>
    </div>
  </form>
</template>
