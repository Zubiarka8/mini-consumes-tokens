<?php

namespace App\Http\Controllers;

use App\Models\Order;
use App\Services\ReturnService;
use App\Services\ShippingService;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\View\View;

class OrderController extends Controller
{
    public function index(Request $request): View
    {
        return view('orders.index', ['orders' => $request->user()->orders()->latest('id')->get()]);
    }

    public function show(Order $order): View
    {
        $this->authorize('view', $order);

        return view('orders.show', ['order' => $order->load(['items', 'events', 'returnRequests.items.orderItem', 'policy'])]);
    }

    public function cancel(Order $order, ShippingService $shipping): RedirectResponse
    {
        $this->authorize('manage', $order);
        $shipping->cancel($order);

        return back()->with('status', "Order {$order->number} was cancelled and fully refunded.");
    }

    public function requestReturn(Request $request, Order $order, ReturnService $returns): RedirectResponse
    {
        $this->authorize('manage', $order);
        $data = $request->validate(['quantities' => 'required|array', 'quantities.*' => 'nullable|integer|min:0|max:99', 'reason' => 'nullable|string|max:200']);
        $returns->request($order, array_map('intval', $data['quantities']), $data['reason'] ?? null);

        return back()->with('status', 'Return requested. A manager will review it.');
    }
}
