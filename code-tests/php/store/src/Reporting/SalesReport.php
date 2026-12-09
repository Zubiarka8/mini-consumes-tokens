<?php
declare(strict_types=1);

namespace Store\Reporting;

use Store\Order\Order;

final class SalesReport
{
    /** @param list<Order> $orders */
    public function totalCents(array $orders): int
    {
        $total = 0;
        foreach ($orders as $order) {
            if ($order->status === 'paid') { $total += $order->totalCents; }
        }
        return $total;
    }
}
