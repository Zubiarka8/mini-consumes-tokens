<?php

namespace App\Services;

use App\Mail\OrderConfirmation;
use App\Models\Address;
use App\Models\CouponRedemption;
use App\Models\Order;
use App\Models\Product;
use App\Models\ReturnPolicy;
use App\Models\User;
use App\Support\StoreException;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Mail;

class CheckoutService
{
    public function __construct(
        private CartService $cart,
        private PricingService $pricing,
        private InventoryService $inventory,
        private PaymentGateway $payments,
        private ShippingService $shipping,
    ) {
    }

    /** One transaction: reserve stock in id order, charge last; a decline rolls everything back. */
    public function placeOrder(User $user, Address $address, string $card, string $idempotencyKey, ?string $couponCode = null): Order
    {
        if ($address->user_id !== $user->id) {
            throw new StoreException('Choose one of your own addresses.', 'address_id');
        }
        $existing = Order::where(['user_id' => $user->id, 'idempotency_key' => $idempotencyKey])->first();
        if ($existing) {
            return $existing;
        }
        $order = DB::transaction(function () use ($user, $address, $card, $idempotencyKey, $couponCode) {
            $lines = $this->cart->lines($user);
            if ($lines->isEmpty()) {
                throw new StoreException('Your cart is empty.');
            }
            // Re-read and lock the rows in a fixed order so concurrent checkouts cannot oversell.
            $locked = Product::whereIn('id', $lines->pluck('product.id'))->orderBy('id')->lockForUpdate()->get()->keyBy('id');
            $lines = $lines->map(fn (array $line) => ['product' => $locked[$line['product']->id], 'quantity' => $line['quantity']]);
            foreach ($lines as $line) {
                if ($line['product']->members_only && ! $user->activeMembership()) {
                    throw new StoreException("{$line['product']->name} is for members only.");
                }
            }
            $quote = $this->pricing->quote($lines, $user, $couponCode);

            $order = Order::create([
                'user_id' => $user->id, 'idempotency_key' => $idempotencyKey, 'status' => Order::PENDING, 'ship_to' => $address->oneLine(),
                'coupon_code' => $quote['coupon']?->code, 'subtotal_cents' => $quote['subtotal'],
                'discount_cents' => $quote['discount'], 'shipping_cents' => $quote['shipping'],
                'total_cents' => $quote['total'], 'policy_version' => ReturnPolicy::active()->version,
            ]);
            $order->update(['number' => sprintf('ORD-%06d', $order->id)]);
            foreach ($lines as $line) {
                $product = $line['product'];
                $order->items()->create(['product_id' => $product->id, 'name' => $product->name,
                    'unit_price_cents' => $product->price_cents, 'quantity' => $line['quantity']]);
                $this->inventory->adjust($product, -$line['quantity'], 'sale', $order->number);
            }
            if ($quote['coupon']) {
                CouponRedemption::create(['coupon_id' => $quote['coupon']->id, 'user_id' => $user->id, 'order_id' => $order->id]);
            }
            $order->events()->create(['status' => Order::PENDING, 'note' => 'Order placed']);
            $this->payments->charge($card, $order->total_cents);
            $this->cart->clear($user);

            return $order;
        });
        // After commit, so a rolled-back order never sends mail.
        Mail::to($user)->send(new OrderConfirmation($order->load('items')));

        return $order;
    }
}
