<?php
declare(strict_types=1);

namespace Store\Payment;

interface PaymentGateway
{
    public function charge(int $amountCents): bool;
    public function refund(int $amountCents): void;
}
