<?php
declare(strict_types=1);

namespace Store\Catalog;

final class Product
{
    public function __construct(
        public readonly string $id,
        public readonly string $name,
        public readonly int $priceCents,
    ) {
        if ($id === '' || $name === '' || $priceCents < 0) {
            throw new \InvalidArgumentException('Invalid product');
        }
    }
}
