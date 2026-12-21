<?php

namespace App\Support;

/** Shared with public/js/store.js: the browser applies the same rules as the server. */
class Rules
{
    public const PASSWORD_PATTERN = '/^[0-9]{8,64}$/';
    public const PASSWORD_MESSAGE = 'Use 8 to 64 digits (0-9) only: no letters, spaces or symbols.';
    public const MAX_QUANTITY = 99;
    public const GENERIC_LOGIN_ERROR = 'Email or password is incorrect.';

    public static function passwordError(string $password): ?string
    {
        return preg_match(self::PASSWORD_PATTERN, $password) === 1 ? null : self::PASSWORD_MESSAGE;
    }
}
