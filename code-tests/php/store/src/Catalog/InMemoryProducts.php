<?php
declare(strict_types=1);

namespace Store\Catalog;

final class InMemoryProducts implements ProductRepository
{
    /** @param list<Product> $products */
    public function __construct(private array $products) {}

    public function search(string $query): array
    {
        return array_values(array_filter($this->products, static fn (Product $product): bool =>
            stripos($product->name, $query) !== false
        ));
    }

    public function get(string $id): Product
    {
        foreach ($this->products as $product) {
            if ($product->id === $id) {
                return $product;
            }
        }
        throw new \InvalidArgumentException('Unknown product');
    }
}
