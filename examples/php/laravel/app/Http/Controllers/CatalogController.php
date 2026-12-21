<?php

namespace App\Http\Controllers;

use App\Models\Category;
use App\Models\Product;
use Illuminate\Http\Request;
use Illuminate\View\View;

class CatalogController extends Controller
{
    public const PER_PAGE = 6;
    public const SORTS = ['name' => ['name', 'asc'], 'price_asc' => ['price_cents', 'asc'], 'price_desc' => ['price_cents', 'desc']];

    public function index(Request $request): View
    {
        $filters = $request->validate([
            'q' => 'nullable|string|max:80', 'category' => 'nullable|string|max:40',
            'in_stock' => 'nullable|boolean', 'sort' => 'nullable|in:'.implode(',', array_keys(self::SORTS)),
        ]);
        [$column, $direction] = self::SORTS[$filters['sort'] ?? 'name'];
        $products = Product::with(['images', 'category'])
            ->when($filters['q'] ?? null, fn ($query, $term) => $query->where(
                fn ($inner) => $inner->where('name', 'like', "%{$term}%")->orWhere('description', 'like', "%{$term}%")))
            ->when($filters['category'] ?? null, fn ($query, $slug) => $query->whereHas('category', fn ($inner) => $inner->where('slug', $slug)))
            ->when($filters['in_stock'] ?? false, fn ($query) => $query->where('stock', '>', 0))
            ->orderBy($column, $direction)->orderBy('id')
            ->paginate(self::PER_PAGE)->withQueryString();

        return view('catalog.index', [
            'products' => $products, 'categories' => Category::orderBy('name')->get(), 'filters' => $filters,
            'favoriteIds' => $request->user()?->favorites()->pluck('products.id')->all() ?? [],
        ]);
    }

    public function show(Request $request, Product $product): View
    {
        return view('catalog.show', [
            'product' => $product->load(['images', 'category']),
            'isFavorite' => $request->user()?->favorites()->whereKey($product->id)->exists() ?? false,
        ]);
    }
}
