<?php

namespace App\Http\Controllers;

use App\Models\Address;
use App\Services\CartService;
use App\Services\CheckoutService;
use App\Services\PricingService;
use App\Support\StoreException;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Str;
use Illuminate\View\View;

class CheckoutController extends Controller
{
    public function __construct(private CartService $cart, private PricingService $pricing, private CheckoutService $checkout)
    {
    }

    public function create(Request $request): View|RedirectResponse
    {
        $user = $request->user();
        $lines = $this->cart->lines($user);
        if ($lines->isEmpty()) {
            return redirect()->route('cart.show')->with('status', 'Your cart is empty.');
        }
        $quote = $this->quoteOrNull($lines, $request);

        return view('checkout.create', [
            'lines' => $lines, 'quote' => $quote ?? $this->pricing->quote($lines, $user),
            'addresses' => $user->addresses()->orderByDesc('is_default')->get(),
            'idempotencyKey' => old('idempotency_key', (string) Str::uuid()),
        ]);
    }

    public function store(Request $request): RedirectResponse
    {
        $data = $request->validate([
            'address_id' => 'required|integer|exists:addresses,id', 'card' => ['required', 'regex:/^[0-9 ]{16,19}$/'],
            'coupon' => 'nullable|string|max:40', 'idempotency_key' => 'required|string|max:64',
        ], ['address_id.*' => 'Choose a delivery address.', 'card.*' => 'Enter a 16-digit card number.']);
        $order = $this->checkout->placeOrder($request->user(), Address::findOrFail($data['address_id']),
            $data['card'], $data['idempotency_key'], $data['coupon'] ?? null);

        return redirect()->route('orders.show', $order)->with('status', "Thank you! Order {$order->number} is confirmed.");
    }

    private function quoteOrNull($lines, Request $request): ?array
    {
        try {
            return $request->filled('coupon') ? $this->pricing->quote($lines, $request->user(), $request->query('coupon')) : null;
        } catch (StoreException) {
            return null;
        }
    }
}
