<?php
declare(strict_types=1);

// Isolated indexing input; the store does not load this file.
$storeCurrency = 'EUR';

function displayPrice(int $cents, ?string $currency = null): string
{
    global $storeCurrency;
    $selectedCurrency = $currency ?? $storeCurrency;
    return $selectedCurrency . ' ' . $cents;
}

interface PriceSource
{
    public function priceCents(): int;
}

abstract class StoreItem implements PriceSource
{
    public function __construct(protected int $price) {}
}

final class SaleItem extends StoreItem
{
    public function priceCents(): int
    {
        return $this->price;
    }

    public function discountedPrice(?int $discount = null): int
    {
        $amount = $discount ?? 0;
        return max(0, $this->priceCents() - $amount);
    }
}
