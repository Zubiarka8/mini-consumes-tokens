<?php
declare(strict_types=1);

namespace Store\Order;

use Store\Cart\Cart;
use Store\Inventory\Stock;
use Store\Payment\PaymentGateway;

final class Checkout
{
    public function __construct(private Stock $stock, private PaymentGateway $payments) {}

    public function place(Cart $cart): Order
    {
        $items = $cart->items();
        if ($items === []) { throw new \InvalidArgumentException('Cart is empty'); }
        $this->stock->reserve($items);
        try {
            if (!$this->payments->charge($cart->totalCents())) {
                throw new \RuntimeException('Payment declined');
            }
        } catch (\Throwable $error) {
            $this->stock->release($items);
            throw $error;
        }
        return new Order($items, $cart->totalCents());
    }

    public function cancel(Order $order): void { $this->reverse($order, 'cancelled'); }
    public function returnOrder(Order $order): void { $this->reverse($order, 'returned'); }

    private function reverse(Order $order, string $status): void
    {
        if ($order->status !== 'paid') { throw new \LogicException('Invalid order transition'); }
        $this->payments->refund($order->totalCents);
        $this->stock->release($order->items);
        $order->status = $status;
    }
}
