<?php

namespace App\Policies;

use App\Models\Order;
use App\Models\User;

class OrderPolicy
{
    /** Owners see their own orders; support and managers see any. */
    public function view(User $user, Order $order): bool
    {
        return $order->user_id === $user->id || $user->hasRole(User::SUPPORT, User::MANAGER);
    }

    public function manage(User $user, Order $order): bool
    {
        return $order->user_id === $user->id;
    }
}
