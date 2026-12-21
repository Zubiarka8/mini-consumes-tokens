<script setup lang="ts">
import { validateLogin } from "#shared/validation";

const route = useRoute();
const { refresh } = useSession();
const form = reactive({ email: "", password: "" });
const f = useFormErrors();
async function submit() {
  if (!f.check(validateLogin(form))) return;
  try {
    await $fetch("/api/auth/login", { method: "POST", body: form });
    await refresh();
    const next = String(route.query.next ?? "/");
    await navigateTo(
      next.startsWith("/") && !next.startsWith("//") ? next : "/",
    );
  } catch (error) {
    // A credentials failure is one generic message; the password is cleared and never echoed back.
    form.password = "";
    f.fail(error);
  }
}
</script>

<template>
  <section
    class="readable mx-auto"
    style="max-width: 28rem"
  >
    <h1>Log in</h1>
    <div
      v-if="f.summary.value"
      class="alert alert-danger"
      role="alert"
    >
      {{ f.summary.value }}
    </div>
    <form
      class="vstack gap-3"
      novalidate
      @submit.prevent="submit"
    >
      <div>
        <label
          class="form-label"
          for="email"
        >
          Email
        </label>
        <input
          v-model="form.email"
          v-bind="f.field('email')"
          class="form-control"
          type="email"
          autocomplete="email"
        />
        <FieldError
          id="email"
          :message="f.errors.email"
        />
      </div>
      <div>
        <label
          class="form-label"
          for="password"
        >
          Password
        </label>
        <input
          v-model="form.password"
          v-bind="f.field('password')"
          class="form-control"
          type="password"
          inputmode="numeric"
          autocomplete="current-password"
        />
        <FieldError
          id="password"
          :message="f.errors.password"
        />
      </div>
      <button
        class="btn btn-primary"
        type="submit"
      >
        Log in
      </button>
    </form>
    <p class="mt-3">
      New here?
      <NuxtLink to="/register">Create an account</NuxtLink>
    </p>
  </section>
</template>
