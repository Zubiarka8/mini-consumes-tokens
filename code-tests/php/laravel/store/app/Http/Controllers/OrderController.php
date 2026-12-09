<?php
namespace App\Http\Controllers;

use App\Models\Order;
use App\Services\CheckoutService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class OrderController
{
    public function __construct(private CheckoutService $checkout) {}

    public function store(Request $request): JsonResponse
    {
        $data = $request->validate([
            'product_id' => ['required', 'integer', 'exists:products,id'],
            'quantity' => ['required', 'integer', 'min:1'],
            'payment_accepted' => ['required', 'boolean'],
        ]);
        $order = $this->checkout->place((int) $data['product_id'], (int) $data['quantity'], (bool) $data['payment_accepted']);
        return response()->json($order, 201);
    }

    public function cancel(Order $order): JsonResponse
    {
        return response()->json($this->checkout->reverse($order, 'cancelled'));
    }

    public function returnOrder(Order $order): JsonResponse
    {
        return response()->json($this->checkout->reverse($order, 'returned'));
    }
}
