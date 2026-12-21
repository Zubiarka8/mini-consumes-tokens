<?php

namespace App\Http\Controllers\Admin;

use App\Http\Controllers\Controller;
use App\Models\Order;
use App\Models\Product;
use App\Models\ReturnRequest;
use App\Services\InventoryService;
use App\Services\ReturnService;
use App\Services\ShippingService;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\View\View;

class DashboardController extends Controller
{
    public function index(Request $request): View
    {
        $filters = $request->validate(['q' => 'nullable|string|max:80', 'status' => 'nullable|in:'.implode(',', array_keys(ShippingService::TRANSITIONS))]);
        $orders = Order::with('user')->latest('id')
            ->when($filters['status'] ?? null, fn ($query, $status) => $query->where('status', $status))
            ->when($filters['q'] ?? null, fn ($query, $term) => $query->where('number', 'like', "%{$term}%")
                ->orWhereHas('user', fn ($inner) => $inner->where('email', 'like', "%{$term}%")))
            ->limit(50)->get();

        return view('admin.dashboard', [
            'orders' => $orders, 'filters' => $filters, 'transitions' => ShippingService::TRANSITIONS,
            'products' => Product::orderBy('name')->get(),
            'returns' => ReturnRequest::with('order')->where('status', ReturnRequest::REQUESTED)->get(),
        ]);
    }

    public function restock(Request $request, Product $product, InventoryService $inventory): RedirectResponse
    {
        $data = $request->validate(['quantity' => 'required|integer|min:1|max:1000'], ['quantity.*' => 'Enter a whole number from 1 to 1000.']);
        $inventory->adjust($product, (int) $data['quantity'], 'restock', 'admin');

        return back()->with('status', "Restocked {$product->name}.");
    }

    public function advance(Request $request, Order $order, ShippingService $shipping): RedirectResponse
    {
        $data = $request->validate(['status' => 'required|in:'.implode(',', array_keys(ShippingService::TRANSITIONS))]);
        $shipping->advance($order, $data['status'], 'Updated by '.$request->user()->name);

        return back()->with('status', "{$order->number} is now {$data['status']}.");
    }

    public function decideReturn(Request $request, ReturnRequest $returnRequest, ReturnService $returns): RedirectResponse
    {
        $decision = $request->validate(['decision' => 'required|in:approve,reject'])['decision'];
        $decision === 'approve' ? $returns->approve($returnRequest) : $returns->reject($returnRequest);

        return back()->with('status', "Return {$decision}d.");
    }
}
