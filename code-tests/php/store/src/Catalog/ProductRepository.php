<?php
declare(strict_types=1);

namespace Store\Catalog;

interface ProductRepository
{
    /** @return list<Product> */
    public function search(string $query): array;
    public function get(string $id): Product;
}
