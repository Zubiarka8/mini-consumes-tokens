<?php

namespace App\Support;

use RuntimeException;

/** A business-rule rejection; `field` names the form input at fault, when one is. */
class StoreException extends RuntimeException
{
    public function __construct(string $message, public readonly ?string $field = null)
    {
        parent::__construct($message);
    }
}
