<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Attributes\Fillable;
use Illuminate\Database\Eloquent\Model;

#[Fillable(['code', 'name', 'monthly_fee_cents', 'discount_percent', 'free_shipping'])]
class MembershipPlan extends Model
{
    public $timestamps = false;

    protected function casts(): array
    {
        return ['free_shipping' => 'boolean'];
    }
}
