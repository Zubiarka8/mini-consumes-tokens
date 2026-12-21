<?php

namespace App\Services;

use App\Models\Product;
use App\Models\StockMovement;
use App\Support\StoreException;

class InventoryService
{
    /** Apply a signed change and record why; stock never goes negative. */
    public function adjust(Product $product, int $delta, string $reason, ?string $reference = null): void
    {
        if (! in_array($reason, StockMovement::REASONS, true)) {
            throw new StoreException("Unknown stock reason: {$reason}.");
        }
        if ($product->stock + $delta < 0) {
            throw new StoreException("Only {$product->stock} of {$product->name} in stock.", 'quantity');
        }
        $product->increment('stock', $delta);
        StockMovement::create(['product_id' => $product->id, 'delta' => $delta, 'reason' => $reason, 'reference' => $reference]);
    }
}
