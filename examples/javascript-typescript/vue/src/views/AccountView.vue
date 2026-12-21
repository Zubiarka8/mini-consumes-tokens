<script setup>
import { reactive, ref } from "vue";
import { nameError, validateAddress } from "../../shared/validation.js";
import { api, rejectIfInvalid } from "../api/client.js";
import FormField from "../components/FormField.vue";
import StatusMessage from "../components/StatusMessage.vue";
import { useAction, useResource } from "../composables/useResource.js";
import { useSessionStore } from "../stores/session.js";

const session = useSessionStore();
const name = ref(session.user.name);
const {
  data: addresses,
  error,
  loading,
  reload,
} = useResource(() => api("/addresses"));
const blank = () => ({
  label: "",
  full_name: "",
  line1: "",
  city: "",
  postal_code: "",
  country: "ES",
  is_default: false,
});
const draft = reactive(blank());
const FIELDS = {
  label: "Label",
  full_name: "Full name",
  line1: "Street",
  city: "City",
  postal_code: "Postal code",
  country: "Country",
};

const profile = useAction(async () => {
  rejectIfInvalid(nameError(name.value) ? { name: nameError(name.value) } : {});
  session.apply({
    ...(await api("/profile", { method: "PUT", body: { name: name.value } })),
    membership: session.membership,
  });
  return "Profile saved.";
});
const addAddress = useAction(async () => {
  rejectIfInvalid(validateAddress(draft));
  await api("/addresses", { method: "POST", body: draft });
  Object.assign(draft, blank());
  await reload();
  return "Address added.";
});
const changeAddress = useAction(async (address, removing) => {
  await api(
    `/addresses/${address.id}`,
    removing
      ? { method: "DELETE" }
      : { method: "PUT", body: { ...address, is_default: true } },
  );
  await reload();
});
</script>

<template>
  <h1>Your account</h1>
  <form
    class="stack narrow"
    novalidate
    @submit.prevent="profile.run()"
  >
    <FormField
      id="profile-name"
      v-model="name"
      label="Name"
      autocomplete="name"
      :error="profile.fieldErrors.value.name"
      @edit="profile.clearField('name')"
    />
    <span class="text-body-secondary">
      {{ session.user.email }} · {{ session.user.role }}
    </span>
    <p
      v-if="profile.error.value"
      class="alert alert-danger"
      role="alert"
    >
      {{ profile.error.value }}
    </p>
    <button
      type="submit"
      class="btn btn-primary"
    >
      Save
    </button>
  </form>
  <p
    v-if="profile.message.value"
    class="status ok"
    role="status"
  >
    {{ profile.message.value }}
  </p>
  <p v-if="session.membership">
    Member: {{ session.membership.name }} until
    {{ new Date(session.membership.expires_at).toLocaleDateString("en-IE") }}
  </p>

  <h2>Addresses</h2>
  <StatusMessage
    :loading="loading"
    :error="error || changeAddress.error.value"
    :empty="addresses && !addresses.length ? 'No addresses yet.' : ''"
  />
  <ul
    v-if="addresses?.length"
    class="list"
  >
    <li
      v-for="address in addresses"
      :key="address.id"
    >
      <strong>{{ address.label }}</strong>
      : {{ address.full_name }}, {{ address.line1 }}, {{ address.postal_code }}
      {{ address.city }},
      {{ address.country }}
      <span
        v-if="address.is_default"
        class="badge rounded-pill text-bg-secondary"
      >
        Default
      </span>
      <button
        v-else
        type="button"
        class="btn btn-link"
        @click="changeAddress.run(address, false)"
      >
        Make default
      </button>
      <button
        type="button"
        class="btn btn-link"
        @click="changeAddress.run(address, true)"
      >
        Delete
      </button>
    </li>
  </ul>
  <form
    class="stack narrow"
    novalidate
    @submit.prevent="addAddress.run()"
  >
    <h3>Add an address</h3>
    <template
      v-for="(label, field) in FIELDS"
      :key="field"
    >
      <FormField
        :id="`address-${field}`"
        v-model="draft[field]"
        :label="label"
        :error="addAddress.fieldErrors.value[field]"
        @edit="addAddress.clearField(field)"
      />
    </template>
    <label class="form-check">
      <input
        v-model="draft.is_default"
        type="checkbox"
        class="form-check-input"
      />
      Make default
    </label>
    <p
      v-if="addAddress.error.value"
      class="alert alert-danger"
      role="alert"
    >
      {{ addAddress.error.value }}
    </p>
    <p
      v-if="addAddress.message.value"
      class="status ok"
      role="status"
    >
      {{ addAddress.message.value }}
    </p>
    <button
      type="submit"
      class="btn btn-primary"
    >
      Add address
    </button>
  </form>
</template>
