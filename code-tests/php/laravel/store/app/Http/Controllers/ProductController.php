<?php
namespace App\Http\Controllers;

use App\Models\Product;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class ProductController
{
    public function index(Request $request): JsonResponse
    {
        $query = $request->string('query')->toString();
        $products = Product::query()->where('name', 'like', '%'.$query.'%')->orderBy('id')->get();
        return response()->json($products);
    }
}
