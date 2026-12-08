<?php
namespace App\Services;

use App\Models\Order;
use App\Models\Product;
use Illuminate\Support\Facades\DB;
use Illuminate\Validation\ValidationException;

class CheckoutService
{
    public function place(int $productId, int $quantity, bool $paymentAccepted): Order
    {
        return DB::transaction(function () use ($productId, $quantity, $paymentAccepted): Order {
            $product = Product::query()->lockForUpdate()->findOrFail($productId);
            if ($quantity < 1 || $product->stock < $quantity) {
                throw ValidationException::withMessages(['quantity' => 'Not enough stock.']);
            }
            if (!$paymentAccepted) {
                throw ValidationException::withMessages(['payment' => 'Payment declined.']);
            }
            $product->decrement('stock', $quantity);
            return Order::create([
                'product_id' => $product->id,
                'quantity' => $quantity,
                'total_cents' => $product->price_cents * $quantity,
                'status' => 'paid',
            ]);
        });
    }

    public function reverse(Order $order, string $status): Order
    {
        if (!in_array($status, ['cancelled', 'returned'], true)) {
            throw new \InvalidArgumentException('Invalid reversal status.');
        }
        return DB::transaction(function () use ($order, $status): Order {
            $order = Order::query()->lockForUpdate()->findOrFail($order->id);
            if ($order->status !== 'paid') {
                throw ValidationException::withMessages(['status' => 'Order already reversed.']);
            }
            $order->product()->increment('stock', $order->quantity);
            $order->update(['status' => $status]);
            return $order;
        });
    }
}
