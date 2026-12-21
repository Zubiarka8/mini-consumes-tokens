<script setup>
import { reactive } from "vue";
import { useRouter } from "vue-router";
import {
  PASSWORD_MAX,
  PASSWORD_MIN,
  validateRegistration,
} from "../../shared/validation.js";
import FormField from "../components/FormField.vue";
import { rejectIfInvalid } from "../api/client.js";
import { useAction } from "../composables/useResource.js";
import { useSessionStore } from "../stores/session.js";

const session = useSessionStore();
const router = useRouter();
const form = reactive({ name: "", email: "", password: "" });
const register = useAction(async () => {
  rejectIfInvalid(validateRegistration(form));
  await session.register(form);
  router.push({ name: "account" });
});
</script>

<template>
  <h1>Create an account</h1>
  <form
    class="stack narrow"
    novalidate
    @submit.prevent="register.run()"
  >
    <p
      v-if="register.error.value"
      class="alert alert-danger"
      role="alert"
    >
      {{ register.error.value }}
    </p>
    <FormField
      id="register-name"
      v-model="form.name"
      label="Name"
      autocomplete="name"
      :error="register.fieldErrors.value.name"
      @edit="register.clearField('name')"
    />
    <FormField
      id="register-email"
      v-model="form.email"
      label="Email"
      type="email"
      autocomplete="email"
      :error="register.fieldErrors.value.email"
      @edit="register.clearField('email')"
    />
    <FormField
      id="register-password"
      v-model="form.password"
      label="Password"
      type="password"
      inputmode="numeric"
      autocomplete="new-password"
      :hint="
        `${PASSWORD_MIN} to ${PASSWORD_MAX} digits (0-9). ` +
        'This local demo accepts digits only.'
      "
      :error="register.fieldErrors.value.password"
      @edit="register.clearField('password')"
    />
    <button
      type="submit"
      :disabled="register.busy.value"
      class="btn btn-primary"
    >
      Register
    </button>
  </form>
</template>
