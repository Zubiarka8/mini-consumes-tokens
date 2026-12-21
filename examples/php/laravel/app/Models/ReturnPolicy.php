<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Attributes\Fillable;
use Illuminate\Database\Eloquent\Model;

#[Fillable(['version', 'window_days', 'restocking_fee_percent', 'is_active', 'summary'])]
class ReturnPolicy extends Model
{
    public $timestamps = false;
    public $incrementing = false;
    protected $primaryKey = 'version';

    protected function casts(): array
    {
        return ['is_active' => 'boolean'];
    }

    public static function active(): self
    {
        return static::where('is_active', true)->firstOrFail();
    }
}
