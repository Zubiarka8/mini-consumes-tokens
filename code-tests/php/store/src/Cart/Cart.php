<?php
declare(strict_types=1);

namespace Store\Cart;

use Store\Catalog\Product;

final class Cart
{
    /** @var array<string, array{product: Product, quantity: int}> */
    private array $items = [];

    public function add(Product $product, int $quantity): void
    {
        if ($quantity <= 0) {
            throw new \InvalidArgumentException('Quantity must be positive');
        }
        $previous = $this->items[$product->id]['quantity'] ?? 0;
        $this->items[$product->id] = ['product' => $product, 'quantity' => $previous + $quantity];
    }

    public function items(): array { return $this->items; }

    public function totalCents(): int
    {
        $total = 0;
        foreach ($this->items as $item) {
            $total += $item['product']->priceCents * $item['quantity'];
        }
        return $total;
    }
}
