<?php

namespace App\Services;

use App\Models\Coupon;
use App\Models\CouponRedemption;
use App\Models\User;
use App\Support\StoreException;
use Illuminate\Support\Collection;

class PricingService
{
    public const SHIPPING_CENTS = 500;
    public const FREE_SHIPPING_FROM_CENTS = 5000;

    /**
     * @param  Collection<int, array{product: \App\Models\Product, quantity: int}>  $lines
     * @return array{subtotal: int, discount: int, shipping: int, total: int, coupon: ?Coupon}
     */
    public function quote(Collection $lines, ?User $user, ?string $couponCode = null): array
    {
        $subtotal = $lines->sum(fn (array $line) => $line['product']->price_cents * $line['quantity']);
        $plan = $user?->activeMembership()?->plan;
        $memberDiscount = $plan ? intdiv($subtotal * $plan->discount_percent, 100) : 0;
        $coupon = $couponCode ? $this->validCoupon($couponCode, $user, $subtotal) : null;
        $couponDiscount = $coupon ? $this->couponDiscount($coupon, $subtotal - $memberDiscount) : 0;
        $discount = $memberDiscount + $couponDiscount;
        $free = $subtotal >= self::FREE_SHIPPING_FROM_CENTS || ($plan?->free_shipping ?? false);
        $shipping = $subtotal === 0 || $free ? 0 : self::SHIPPING_CENTS;

        return ['subtotal' => $subtotal, 'discount' => $discount, 'shipping' => $shipping,
            'total' => $subtotal - $discount + $shipping, 'coupon' => $coupon];
    }

    /** Each rejection has its own message. */
    public function validCoupon(string $code, ?User $user, int $subtotal): Coupon
    {
        $coupon = Coupon::where('code', strtoupper(trim($code)))->first();
        if (! $coupon) {
            throw new StoreException('That coupon code does not exist.', 'coupon');
        }
        if (now()->lt($coupon->valid_from)) {
            throw new StoreException('That coupon is not valid yet.', 'coupon');
        }
        if (now()->gt($coupon->valid_until)) {
            throw new StoreException('That coupon has expired.', 'coupon');
        }
        if ($subtotal < $coupon->min_subtotal_cents) {
            throw new StoreException('Spend at least '.\App\Support\Money::format($coupon->min_subtotal_cents).' to use this coupon.', 'coupon');
        }
        if ($coupon->members_only && ! $user?->activeMembership()) {
            throw new StoreException('That coupon is for members only.', 'coupon');
        }
        if ($coupon->max_redemptions !== null && $coupon->redemptions()->count() >= $coupon->max_redemptions) {
            throw new StoreException('That coupon has reached its usage limit.', 'coupon');
        }
        if ($user && CouponRedemption::where(['coupon_id' => $coupon->id, 'user_id' => $user->id])->exists()) {
            throw new StoreException('You have already used that coupon.', 'coupon');
        }

        return $coupon;
    }

    /** `value` is a percent for percent coupons and whole currency units for fixed ones. */
    public function couponDiscount(Coupon $coupon, int $amount): int
    {
        $discount = $coupon->kind === 'percent' ? intdiv($amount * $coupon->value, 100) : $coupon->value * 100;

        return min($discount, $amount);
    }
}
