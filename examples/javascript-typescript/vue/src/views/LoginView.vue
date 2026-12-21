<script setup>
import { reactive } from "vue";
import { useRoute, useRouter } from "vue-router";
import { validateLogin } from "../../shared/validation.js";
import FormField from "../components/FormField.vue";
import { rejectIfInvalid } from "../api/client.js";
import { useAction } from "../composables/useResource.js";
import { useSessionStore } from "../stores/session.js";

const session = useSessionStore();
const route = useRoute();
const router = useRouter();
const form = reactive({ email: "", password: "" });
// Only same-site paths are accepted as a post-login destination.
const safeNext = () =>
  typeof route.query.next === "string" &&
  route.query.next.startsWith("/") &&
  !route.query.next.startsWith("//")
    ? route.query.next
    : "/";
const login = useAction(async () => {
  rejectIfInvalid(validateLogin(form));
  try {
    await session.login(form);
  } catch (failure) {
    // Keep the email, drop the rejected password.
    form.password = "";
    throw failure;
  }
  router.push(safeNext());
});
</script>

<template>
  <h1>Log in</h1>
  <!-- novalidate: errors are shown as page text below each field, not as browser tooltips. -->
  <form
    class="stack narrow"
    novalidate
    @submit.prevent="login.run()"
  >
    <p
      v-if="login.error.value"
      class="alert alert-danger"
      role="alert"
    >
      {{ login.error.value }}
    </p>
    <FormField
      id="login-email"
      v-model="form.email"
      label="Email"
      type="email"
      autocomplete="username"
      :error="login.fieldErrors.value.email"
      @edit="login.clearField('email')"
    />
    <FormField
      id="login-password"
      v-model="form.password"
      label="Password"
      type="password"
      inputmode="numeric"
      autocomplete="current-password"
      :error="login.fieldErrors.value.password"
      @edit="login.clearField('password')"
    />
    <button
      type="submit"
      :disabled="login.busy.value"
      class="btn btn-primary"
    >
      Log in
    </button>
    <p>
      New here?
      <RouterLink :to="{ name: 'register', query: route.query }">
        Create an account
      </RouterLink>
    </p>
  </form>
</template>
