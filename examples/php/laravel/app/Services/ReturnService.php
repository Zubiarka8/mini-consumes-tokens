<?php

namespace App\Services;

use App\Models\Order;
use App\Models\OrderItem;
use App\Models\ReturnRequest;
use App\Support\StoreException;
use Illuminate\Support\Facades\DB;

class ReturnService
{
    public function __construct(private InventoryService $inventory)
    {
    }

    /**
     * @param  array<int, int>  $quantities  order item id => quantity to return
     */
    public function request(Order $order, array $quantities, ?string $reason = null): ReturnRequest
    {
        if ($order->status !== Order::DELIVERED) {
            throw new StoreException('Only delivered orders can be returned.');
        }
        $window = $order->policy->window_days;
        if ($order->deliveredAt()?->addDays($window)->isPast()) {
            throw new StoreException("The {$window}-day return window for this order has closed.");
        }

        return DB::transaction(function () use ($order, $quantities, $reason) {
            $refund = 0;
            $request = $order->returnRequests()->create(['refund_cents' => 0, 'reason' => $reason]);
            foreach (array_filter($quantities) as $itemId => $quantity) {
                $item = $order->items()->find($itemId) ?? throw new StoreException('That item is not part of this order.');
                if ($quantity < 0 || $quantity > $item->returnable()) {
                    throw new StoreException("You can return at most {$item->returnable()} of {$item->name}.", "quantity_{$itemId}");
                }
                $item->increment('returned_quantity', $quantity);
                $request->items()->create(['order_item_id' => $item->id, 'quantity' => $quantity]);
                $refund += $this->lineRefund($order, $item, $quantity);
            }
            if ($request->items()->count() === 0) {
                throw new StoreException('Choose at least one item to return.');
            }
            // Never refund more than was paid, across every return on this order.
            $refund = min($refund, $order->total_cents - $order->refunded_cents - $this->pendingRefunds($order, $request));
            $request->update(['refund_cents' => max($refund, 0)]);

            return $request;
        });
    }

    /** Pro rata share of the order discount, minus the restocking fee from the policy stored on the order. */
    public function lineRefund(Order $order, OrderItem $item, int $quantity): int
    {
        $gross = $item->unit_price_cents * $quantity;
        $discountShare = $order->subtotal_cents > 0 ? intdiv($order->discount_cents * $gross, $order->subtotal_cents) : 0;
        $net = $gross - $discountShare;

        return $net - intdiv($net * $order->policy->restocking_fee_percent, 100);
    }

    public function approve(ReturnRequest $request): void
    {
        $this->assertOpen($request);
        DB::transaction(function () use ($request) {
            foreach ($request->items()->with('orderItem.product')->get() as $returned) {
                $this->inventory->adjust($returned->orderItem->product, $returned->quantity, 'return', $request->order->number);
            }
            $request->order->increment('refunded_cents', $request->refund_cents);
            $request->update(['status' => ReturnRequest::APPROVED]);
        });
    }

    public function reject(ReturnRequest $request): void
    {
        $this->assertOpen($request);
        DB::transaction(function () use ($request) {
            foreach ($request->items()->get() as $returned) {
                $returned->orderItem->decrement('returned_quantity', $returned->quantity);
            }
            $request->update(['status' => ReturnRequest::REJECTED]);
        });
    }

    private function assertOpen(ReturnRequest $request): void
    {
        if ($request->status !== ReturnRequest::REQUESTED) {
            throw new StoreException('This return has already been decided.');
        }
    }

    private function pendingRefunds(Order $order, ReturnRequest $except): int
    {
        return (int) $order->returnRequests()->where('status', ReturnRequest::REQUESTED)->whereKeyNot($except->id)->sum('refund_cents');
    }
}
