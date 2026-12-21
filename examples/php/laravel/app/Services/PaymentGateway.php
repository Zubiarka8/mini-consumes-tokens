<?php

namespace App\Services;

use App\Support\StoreException;

/** Simulated in process: no network, no real card data. */
class PaymentGateway
{
    public const TEST_CARD = '4242 4242 4242 4242';
    public const DECLINED_CARD = '4000 0000 0000 0002';

    public function charge(string $card, int $cents): string
    {
        $digits = preg_replace('/\D/', '', $card);
        if (strlen($digits) !== 16) {
            throw new StoreException('Enter a 16-digit card number.', 'card');
        }
        if ($digits === preg_replace('/\D/', '', self::DECLINED_CARD)) {
            throw new StoreException('The payment was declined. Nothing was charged.', 'card');
        }

        return 'PAY-'.substr(hash('sha256', $digits.$cents.microtime()), 0, 10);
    }
}
