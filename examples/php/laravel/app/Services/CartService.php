<?php

namespace App\Services;

use App\Models\Product;
use App\Models\User;
use App\Support\Rules;
use App\Support\StoreException;
use Illuminate\Support\Collection;

/** Guest carts live in the session, signed-in carts in cart_items. Both are product id => quantity. */
class CartService
{
    private const SESSION_KEY = 'cart';

    public function quantities(?User $user): array
    {
        return $user
            ? $user->cartItems()->pluck('quantity', 'product_id')->all()
            : session(self::SESSION_KEY, []);
    }

    /** @return Collection<int, array{product: Product, quantity: int}> */
    public function lines(?User $user): Collection
    {
        $quantities = $this->quantities($user);
        $products = Product::with('images')->whereIn('id', array_keys($quantities))->orderBy('id')->get();

        return $products->map(fn (Product $product) => ['product' => $product, 'quantity' => $quantities[$product->id]]);
    }

    public function add(?User $user, Product $product, int $quantity): void
    {
        $this->set($user, $product, ($this->quantities($user)[$product->id] ?? 0) + $quantity);
    }

    public function set(?User $user, Product $product, int $quantity): void
    {
        if ($quantity < 0 || $quantity > Rules::MAX_QUANTITY) {
            throw new StoreException('Enter a number from 1 to '.Rules::MAX_QUANTITY.'.', 'quantity');
        }
        if ($quantity === 0) {
            $this->remove($user, $product);

            return;
        }
        if ($product->members_only && ! $user?->activeMembership()) {
            throw new StoreException("{$product->name} is for members only. Join a plan to buy it.", 'quantity');
        }
        if ($quantity > $product->stock) {
            throw new StoreException("Only {$product->stock} of {$product->name} in stock.", 'quantity');
        }
        $this->write($user, [$product->id => $quantity] + $this->quantities($user));
    }

    public function remove(?User $user, Product $product): void
    {
        $quantities = $this->quantities($user);
        unset($quantities[$product->id]);
        $this->write($user, $quantities);
    }

    public function clear(?User $user): void
    {
        $this->write($user, []);
    }

    /** On login: add the guest cart to the account cart, capped at stock; skip members-only items for non-members. */
    public function mergeGuestInto(User $user, array $guest): void
    {
        $merged = $this->quantities($user);
        foreach (Product::whereIn('id', array_keys($guest))->get() as $product) {
            if ($product->members_only && ! $user->activeMembership()) {
                continue;
            }
            $total = min(($merged[$product->id] ?? 0) + $guest[$product->id], $product->stock, Rules::MAX_QUANTITY);
            if ($total > 0) {
                $merged[$product->id] = $total;
            }
        }
        $this->write($user, $merged);
    }

    private function write(?User $user, array $quantities): void
    {
        if (! $user) {
            session([self::SESSION_KEY => $quantities]);

            return;
        }
        $user->cartItems()->delete();
        foreach ($quantities as $productId => $quantity) {
            $user->cartItems()->create(['product_id' => $productId, 'quantity' => $quantity]);
        }
    }
}
