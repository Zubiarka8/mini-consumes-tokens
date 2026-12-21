import { computed } from "vue";
import { useRoute, useRouter } from "vue-router";

const DEFAULTS = { q: "", category: "", in_stock: "", sort: "name", page: "1" };

// The URL is the single source of truth for catalog filters, so results are shareable and
// survive reloads.
export function useCatalogQuery() {
  const route = useRoute();
  const router = useRouter();
  const filters = computed(() => ({ ...DEFAULTS, ...route.query }));

  function update(changes) {
    const next = { ...filters.value, page: "1", ...changes };
    const query = Object.fromEntries(
      Object.entries(next).filter(
        ([key, value]) => value && value !== DEFAULTS[key],
      ),
    );
    router.push({ name: "catalog", query });
  }

  return { filters, update };
}
