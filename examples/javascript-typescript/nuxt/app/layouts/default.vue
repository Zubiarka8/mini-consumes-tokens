<script setup lang="ts">
const { user, isStaff, isManager, logout } = useSession();
const { notice } = useCart();
const open = ref(false);
const route = useRoute();
watch(
  () => route.fullPath,
  () => {
    open.value = false;
    notice.value = null;
  },
);
</script>

<template>
  <div class="d-flex flex-column min-vh-100">
    <a
      class="visually-hidden-focusable btn btn-light m-2"
      href="#main"
    >
      Skip to content
    </a>
    <nav
      class="navbar navbar-expand-lg bg-dark"
      data-bs-theme="dark"
      aria-label="Main"
    >
      <div class="container">
        <NuxtLink
          class="navbar-brand fw-semibold"
          to="/"
        >
          Mudskipper Supply
        </NuxtLink>
        <button
          class="navbar-toggler"
          type="button"
          :aria-expanded="open"
          aria-controls="main-nav"
          aria-label="Toggle navigation"
          @click="open = !open"
        >
          <span class="navbar-toggler-icon" />
        </button>
        <div
          id="main-nav"
          class="collapse navbar-collapse"
          :class="{ show: open }"
        >
          <ul class="navbar-nav me-auto">
            <li class="nav-item">
              <NuxtLink
                class="nav-link"
                to="/"
              >
                Catalog
              </NuxtLink>
            </li>
            <li class="nav-item">
              <NuxtLink
                class="nav-link"
                to="/cart"
              >
                Cart
              </NuxtLink>
            </li>
            <template v-if="user">
              <li class="nav-item">
                <NuxtLink
                  class="nav-link"
                  to="/favorites"
                >
                  Favorites
                </NuxtLink>
              </li>
              <li class="nav-item">
                <NuxtLink
                  class="nav-link"
                  to="/orders"
                >
                  Orders
                </NuxtLink>
              </li>
              <li class="nav-item">
                <NuxtLink
                  class="nav-link"
                  to="/account"
                >
                  Account
                </NuxtLink>
              </li>
            </template>
            <li
              v-if="isStaff"
              class="nav-item"
            >
              <NuxtLink
                class="nav-link"
                to="/admin"
              >
                Admin
              </NuxtLink>
            </li>
            <li
              v-if="isManager"
              class="nav-item"
            >
              <NuxtLink
                class="nav-link"
                to="/admin/coupons"
              >
                Coupons
              </NuxtLink>
            </li>
            <li
              v-if="isManager"
              class="nav-item"
            >
              <NuxtLink
                class="nav-link"
                to="/admin/policies"
              >
                Return policies
              </NuxtLink>
            </li>
          </ul>
          <div class="d-flex flex-wrap gap-2 align-items-center py-2 py-lg-0">
            <template v-if="user">
              <span class="navbar-text small">
                {{ user.name }} · {{ user.role }}
                <template v-if="user.plan_code">
                  · {{ user.plan_code }} member
                </template>
              </span>
              <button
                class="btn btn-outline-light btn-sm"
                type="button"
                @click="logout"
              >
                Log out
              </button>
            </template>
            <template v-else>
              <NuxtLink
                class="btn btn-outline-light"
                to="/login"
              >
                Log in
              </NuxtLink>
              <NuxtLink
                class="btn btn-light"
                to="/register"
              >
                Register
              </NuxtLink>
            </template>
          </div>
        </div>
      </div>
    </nav>
    <main
      id="main"
      class="container py-4 flex-grow-1"
    >
      <div
        v-if="notice"
        :class="`alert alert-${notice.kind}`"
        role="status"
      >
        {{ notice.text }}
      </div>
      <slot />
    </main>
    <footer class="border-top py-3 small text-body-secondary">
      <div class="container">
        Fictional demo shop. Payments, shipping and email are simulated locally.
        Photos: Wikimedia Commons, credited on each product page.
      </div>
    </footer>
  </div>
</template>
