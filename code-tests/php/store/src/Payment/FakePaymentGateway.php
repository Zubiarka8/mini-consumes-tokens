<?php
declare(strict_types=1);

namespace Store\Payment;

final class FakePaymentGateway implements PaymentGateway
{
    public int $netCents = 0;

    public function __construct(private bool $accept = true) {}

    public function charge(int $amountCents): bool
    {
        if (!$this->accept) { return false; }
        $this->netCents += $amountCents;
        return true;
    }

    public function refund(int $amountCents): void { $this->netCents -= $amountCents; }
}
