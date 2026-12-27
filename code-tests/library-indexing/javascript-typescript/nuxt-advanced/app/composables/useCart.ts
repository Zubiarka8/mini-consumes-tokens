export function useCart() {
  const ids = useState<string[]>('cart', () => []);
  const count = computed(() => ids.value.length);
  function add(id: string) {
    ids.value = [...ids.value, id];
  }
  return { ids, count, add };
}
