<?php
namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;

class Product extends Model
{
    protected $fillable = ['name', 'price_cents', 'stock'];

    public function orders(): HasMany
    {
        return $this->hasMany(Order::class);
    }
}
