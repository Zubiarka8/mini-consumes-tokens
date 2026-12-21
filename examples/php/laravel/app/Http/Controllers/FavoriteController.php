<?php

namespace App\Http\Controllers;

use App\Models\Product;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\View\View;

class FavoriteController extends Controller
{
    public function index(Request $request): View
    {
        return view('catalog.favorites', ['products' => $request->user()->favorites()->with('images')->orderBy('name')->get()]);
    }

    public function store(Request $request, Product $product): RedirectResponse
    {
        $request->user()->favorites()->syncWithoutDetaching([$product->id]);

        return back()->with('status', "{$product->name} added to your favorites.");
    }

    public function destroy(Request $request, Product $product): RedirectResponse
    {
        $request->user()->favorites()->detach($product->id);

        return back()->with('status', "{$product->name} removed from your favorites.");
    }
}
