<?php

namespace App\Http\Controllers;

use App\Models\Product;
use App\Services\CartService;
use App\Services\PricingService;
use App\Support\Rules;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\View\View;

class CartController extends Controller
{
    public function __construct(private CartService $cart, private PricingService $pricing)
    {
    }

    public function show(Request $request): View
    {
        $lines = $this->cart->lines($request->user());

        return view('cart.show', ['lines' => $lines, 'quote' => $this->pricing->quote($lines, $request->user())]);
    }

    public function store(Request $request, Product $product): RedirectResponse
    {
        $quantity = $this->quantity($request, 1);
        $this->cart->add($request->user(), $product, $quantity);

        return back()->with('status', "Added {$quantity} × {$product->name} to your cart.");
    }

    public function update(Request $request, Product $product): RedirectResponse
    {
        $this->cart->set($request->user(), $product, $this->quantity($request, 0));

        return redirect()->route('cart.show')->with('status', 'Cart updated.');
    }

    public function destroy(Request $request, Product $product): RedirectResponse
    {
        $this->cart->remove($request->user(), $product);

        return redirect()->route('cart.show')->with('status', "{$product->name} removed from your cart.");
    }

    public function empty(Request $request): RedirectResponse
    {
        $this->cart->clear($request->user());

        return redirect()->route('cart.show')->with('status', 'Your cart is empty.');
    }

    private function quantity(Request $request, int $min): int
    {
        return (int) $request->validate(
            ['quantity' => "required|integer|min:{$min}|max:".Rules::MAX_QUANTITY],
            ['quantity.*' => 'Enter a number from '.max($min, 1).' to '.Rules::MAX_QUANTITY.'.'],
        )['quantity'];
    }
}
