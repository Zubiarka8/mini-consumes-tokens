<?php

namespace App\Services;

use App\Models\Order;
use App\Models\ShipmentEvent;
use App\Support\StoreException;

class ShippingService
{
    /** Allowed moves; cancellation is only possible before the parcel is in transit. */
    public const TRANSITIONS = [
        Order::PENDING => [Order::PACKED, Order::CANCELLED],
        Order::PACKED => [Order::IN_TRANSIT, Order::CANCELLED],
        Order::IN_TRANSIT => [Order::DELIVERED],
        Order::DELIVERED => [],
        Order::CANCELLED => [],
    ];

    public function __construct(private InventoryService $inventory)
    {
    }

    public function advance(Order $order, string $status, ?string $note = null): void
    {
        if (! in_array($status, self::TRANSITIONS[$order->status] ?? [], true)) {
            throw new StoreException("An order that is {$order->status} cannot become {$status}.");
        }
        $order->status = $status;
        if ($status === Order::IN_TRANSIT) {
            $order->tracking_number = sprintf('TRK%08d', $order->id * 7919 % 100000000);
        }
        if ($status === Order::CANCELLED) {
            $this->release($order);
        }
        $order->save();
        ShipmentEvent::create(['order_id' => $order->id, 'status' => $status, 'note' => $note]);
    }

    /** Customer cancellation: only before dispatch, with stock released and a full refund. */
    public function cancel(Order $order): void
    {
        if (! in_array($order->status, [Order::PENDING, Order::PACKED], true)) {
            throw new StoreException('This order has already been dispatched and can no longer be cancelled.');
        }
        $this->advance($order, Order::CANCELLED, 'Cancelled by customer');
    }

    private function release(Order $order): void
    {
        foreach ($order->items()->with('product')->get() as $item) {
            $this->inventory->adjust($item->product, $item->quantity, 'cancellation', $order->number);
        }
        $order->refunded_cents = $order->total_cents;
    }
}
