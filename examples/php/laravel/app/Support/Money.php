<?php

namespace App\Support;

class Money
{
    public const CURRENCY_SYMBOL = '€';

    public static function format(int $cents): string
    {
        return self::CURRENCY_SYMBOL.number_format($cents / 100, 2);
    }
}
