<?php
declare(strict_types=1);

namespace Store\Order;

final class Order
{
    public string $status = 'paid';

    public function __construct(public readonly array $items, public readonly int $totalCents) {}
}
