<?php
declare(strict_types=1);

namespace Store\Inventory;

final class Stock
{
    /** @param array<string, int> $available */
    public function __construct(private array $available) {}

    public function quantity(string $id): int { return $this->available[$id] ?? 0; }

    public function reserve(array $items): void
    {
        foreach ($items as $id => $item) {
            if ($this->quantity($id) < $item['quantity']) {
                throw new \RuntimeException('Out of stock');
            }
        }
        foreach ($items as $id => $item) {
            $this->available[$id] -= $item['quantity'];
        }
    }

    public function release(array $items): void
    {
        foreach ($items as $id => $item) {
            $this->available[$id] = $this->quantity($id) + $item['quantity'];
        }
    }
}
