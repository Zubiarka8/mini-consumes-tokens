<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Attributes\Fillable;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;

#[Fillable(['number', 'user_id', 'idempotency_key', 'status', 'ship_to', 'coupon_code', 'subtotal_cents',
    'discount_cents', 'shipping_cents', 'total_cents', 'refunded_cents', 'policy_version', 'tracking_number'])]
class Order extends Model
{
    public const PENDING = 'pending';
    public const PACKED = 'packed';
    public const IN_TRANSIT = 'in_transit';
    public const DELIVERED = 'delivered';
    public const CANCELLED = 'cancelled';

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }

    public function items(): HasMany
    {
        return $this->hasMany(OrderItem::class);
    }

    public function events(): HasMany
    {
        return $this->hasMany(ShipmentEvent::class)->orderBy('id');
    }

    public function returnRequests(): HasMany
    {
        return $this->hasMany(ReturnRequest::class);
    }

    public function policy(): BelongsTo
    {
        return $this->belongsTo(ReturnPolicy::class, 'policy_version');
    }

    public function deliveredAt(): ?\Illuminate\Support\Carbon
    {
        return $this->events->firstWhere('status', self::DELIVERED)?->created_at;
    }
}
