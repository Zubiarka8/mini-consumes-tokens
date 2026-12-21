export function useCart() {
  const count = useState("cart-count", () => 0);
  const notice = useState<{ kind: "success" | "danger"; text: string } | null>(
    "cart-notice",
    () => null,
  );

  // Resolves to null on success, or the failure so a form can place it on its field.
  async function add(
    productId: number,
    quantity = 1,
    name = "Item",
  ): Promise<unknown> {
    try {
      const result = await $fetch<{ count: number }>("/api/cart/items", {
        method: "POST",
        body: { productId, quantity, mode: "add" },
      });
      count.value = result.count;
      notice.value = { kind: "success", text: `${name} added to your cart` };
      return null;
    } catch (error) {
      notice.value = { kind: "danger", text: errorMessage(error) };
      return error;
    }
  }

  return { count, notice, add };
}
