<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Attributes\Fillable;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;

#[Fillable(['code', 'kind', 'value', 'min_subtotal_cents', 'members_only', 'valid_from', 'valid_until', 'max_redemptions'])]
class Coupon extends Model
{
    public $timestamps = false;

    protected function casts(): array
    {
        return ['members_only' => 'boolean', 'valid_from' => 'datetime', 'valid_until' => 'datetime'];
    }

    public function redemptions(): HasMany
    {
        return $this->hasMany(CouponRedemption::class);
    }
}
