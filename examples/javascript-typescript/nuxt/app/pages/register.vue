<script setup lang="ts">
import { validateRegistration } from "#shared/validation";

const { refresh } = useSession();
const form = reactive({
  name: "",
  email: "",
  password: "",
  password_confirm: "",
});
const f = useFormErrors();

async function submit() {
  if (!f.check(validateRegistration(form))) return;
  try {
    await $fetch("/api/auth/register", { method: "POST", body: form });
    await refresh();
    await navigateTo("/account");
  } catch (error) {
    f.fail(error);
  }
}
</script>

<template>
  <section
    class="readable mx-auto"
    style="max-width: 28rem"
  >
    <h1>Create an account</h1>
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
          for="name"
        >
          Name
        </label>
        <input
          v-model="form.name"
          v-bind="f.field('name')"
          class="form-control"
          autocomplete="name"
        />
        <FieldError
          id="name"
          :message="f.errors.name"
        />
      </div>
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
          v-bind="f.field('password', 'password-help')"
          class="form-control"
          type="password"
          inputmode="numeric"
          autocomplete="new-password"
        />
        <div
          id="password-help"
          class="form-text"
        >
          8 to 64 digits (0-9). Leading zeros count; letters, spaces and symbols
          are not allowed.
        </div>
        <FieldError
          id="password"
          :message="f.errors.password"
        />
      </div>
      <div>
        <label
          class="form-label"
          for="password_confirm"
        >
          Confirm password
        </label>
        <input
          v-model="form.password_confirm"
          v-bind="f.field('password_confirm')"
          class="form-control"
          type="password"
          inputmode="numeric"
          autocomplete="new-password"
        />
        <FieldError
          id="password_confirm"
          :message="f.errors.password_confirm"
        />
      </div>
      <button
        class="btn btn-primary"
        type="submit"
      >
        Register
      </button>
    </form>
  </section>
</template>
