import { addToCartAction, toggleFavoriteAction } from "../app/actions.ts";

// Cart and favorite buttons used on cards and product pages; guests get a
// sign-in link for favorites.
export default function ProductActions({
  productId,
  inStock,
  favorite,
  signedIn,
  back,
  quantity = false,
  max = 1,
}: {
  productId: number;
  inStock: boolean;
  favorite: boolean;
  signedIn: boolean;
  back: string;
  quantity?: boolean;
  max?: number;
}) {
  return (
    <div className="flex flex-wrap items-end gap-2">
      <form
        action={addToCartAction}
        className="flex items-end gap-2"
      >
        <input
          type="hidden"
          name="productId"
          value={productId}
        />
        <input
          type="hidden"
          name="back"
          value={back}
        />
        {quantity && inStock && (
          <label className="w-20">
            <span className="label">Quantity</span>
            <input
              className="field"
              type="number"
              name="quantity"
              min={1}
              max={max}
              defaultValue={1}
              inputMode="numeric"
            />
          </label>
        )}
        <button
          className="btn btn-primary"
          disabled={!inStock}
        >
          {inStock ? "Add to cart" : "Out of stock"}
        </button>
      </form>
      {signedIn ? (
        <form action={toggleFavoriteAction}>
          <input
            type="hidden"
            name="productId"
            value={productId}
          />
          <input
            type="hidden"
            name="back"
            value={back}
          />
          <button
            className="btn"
            aria-pressed={favorite}
          >
            {favorite ? "♥ Saved" : "♡ Save"}
          </button>
        </form>
      ) : (
        <a
          className="btn"
          href={`/login?next=${encodeURIComponent(back)}`}
        >
          Sign in to save
        </a>
      )}
    </div>
  );
}
