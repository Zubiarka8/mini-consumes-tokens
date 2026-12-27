export function createCatalog(seed) {
  const items = [...seed];
  return {
    list(query = '') {
      const needle = query.trim().toLowerCase();
      return items.filter((item) => item.name.toLowerCase().includes(needle));
    },
    find(id) {
      return items.find((item) => item.id === id) ?? null;
    },
    add(input) {
      const item = { id: `p${items.length + 1}`, name: input.name.trim(), price: input.price };
      items.push(item);
      return item;
    },
  };
}
