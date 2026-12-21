<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Attributes\Fillable;
use Illuminate\Database\Eloquent\Model;

#[Fillable(['product_id', 'position', 'path', 'alt_text'])]
class ProductImage extends Model
{
    public $timestamps = false;
}
