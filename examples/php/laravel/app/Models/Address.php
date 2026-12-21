<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Attributes\Fillable;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

#[Fillable(['user_id', 'label', 'recipient', 'line1', 'city', 'postal_code', 'is_default'])]
class Address extends Model
{
    public $timestamps = false;

    protected function casts(): array
    {
        return ['is_default' => 'boolean'];
    }

    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }

    public function oneLine(): string
    {
        return "{$this->recipient}, {$this->line1}, {$this->postal_code} {$this->city}";
    }
}
