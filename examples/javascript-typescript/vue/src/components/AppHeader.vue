<script setup>
import { useRouter } from "vue-router";
import { ref, watch } from "vue";
import { useCartStore } from "../stores/cart.js";
import { useSessionStore } from "../stores/session.js";

const session = useSessionStore();
const cart = useCartStore();
const router = useRouter();
// Bootstrap's collapse markup driven by Vue state, so the Bootstrap JS bundle is not needed.
const menuOpen = ref(false);
watch(
  () => router.currentRoute.value.fullPath,
  () => (menuOpen.value = false),
);

async function logout() {
  await session.logout();
  router.push({ name: "catalog" });
}
</script>

<template>
  <a
    class="skip visually-hidden-focusable"
    href="#main"
  >
    Skip to content
  </a>
  <header
    class="navbar navbar-expand-lg bg-dark border-bottom"
    data-bs-theme="dark"
  >
    <nav
      class="container"
      aria-label="Main"
    >
      <RouterLink
        class="navbar-brand fw-bold"
        :to="{ name: 'catalog' }"
      >
        Larder &amp; Ledger
      </RouterLink>
      <button
        type="button"
        class="navbar-toggler"
        aria-controls="main-nav"
        :aria-expanded="menuOpen"
        aria-label="Toggle navigation"
        @click="menuOpen = !menuOpen"
      >
        <span class="navbar-toggler-icon" />
      </button>
      <div
        id="main-nav"
        class="collapse navbar-collapse"
        :class="{ show: menuOpen }"
      >
        <ul class="navbar-nav me-auto">
          <li class="nav-item">
            <RouterLink
              class="nav-link"
              :to="{ name: 'catalog' }"
            >
              Catalog
            </RouterLink>
          </li>
          <li class="nav-item">
            <RouterLink
              class="nav-link"
              :to="{ name: 'membership' }"
            >
              Membership
            </RouterLink>
          </li>
          <template v-if="session.user">
            <li class="nav-item">
              <RouterLink
                class="nav-link"
                :to="{ name: 'favorites' }"
              >
                Favorites
              </RouterLink>
            </li>
            <li class="nav-item">
              <RouterLink
                class="nav-link"
                :to="{ name: 'orders' }"
              >
                Orders
              </RouterLink>
            </li>
            <li
              v-if="session.isStaff"
              class="nav-item"
            >
              <RouterLink
                class="nav-link"
                :to="{ name: 'admin' }"
              >
                Admin
              </RouterLink>
            </li>
          </template>
        </ul>
        <ul class="navbar-nav align-items-lg-center">
          <li class="nav-item">
            <RouterLink
              class="nav-link"
              :to="{ name: 'cart' }"
            >
              Cart ({{ cart.count }})
            </RouterLink>
          </li>
          <template v-if="session.user">
            <li class="nav-item">
              <RouterLink
                class="nav-link"
                :to="{ name: 'account' }"
              >
                {{ session.user.name }}
              </RouterLink>
            </li>
            <li class="nav-item">
              <button
                type="button"
                class="btn btn-outline-light ms-lg-2 my-2 my-lg-0"
                @click="logout"
              >
                Log out
              </button>
            </li>
          </template>
          <template v-else>
            <li class="nav-item">
              <RouterLink
                class="nav-link"
                :to="{ name: 'login' }"
              >
                Log in
              </RouterLink>
            </li>
            <li class="nav-item">
              <RouterLink
                class="nav-link"
                :to="{ name: 'register' }"
              >
                Register
              </RouterLink>
            </li>
          </template>
        </ul>
      </div>
    </nav>
  </header>
</template>
