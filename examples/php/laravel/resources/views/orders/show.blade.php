@extends('layouts.app', ['title' => $order->number])
@section('content')
<h1>Order {{ $order->number }}</h1>
<p>Status: <span class="badge text-bg-primary">{{ $order->status }}</span> @if ($order->tracking_number) · Tracking {{ $order->tracking_number }} @endif</p>
<p>Ship to: {{ $order->ship_to }}</p>
<x-summary />
<div class="table-responsive"><table class="table"><thead><tr><th>Item</th><th>Qty</th><th>Price</th><th>Returned</th></tr></thead><tbody>
@foreach ($order->items as $item)<tr><td>{{ $item->name }}</td><td>{{ $item->quantity }}</td><td>{{ \App\Support\Money::format($item->unit_price_cents) }}</td><td>{{ $item->returned_quantity }}</td></tr>@endforeach
</tbody></table></div>
<p>Subtotal {{ \App\Support\Money::format($order->subtotal_cents) }} · Discount −{{ \App\Support\Money::format($order->discount_cents) }} · Shipping {{ \App\Support\Money::format($order->shipping_cents) }} ·
  <strong>Total {{ \App\Support\Money::format($order->total_cents) }}</strong> · Refunded {{ \App\Support\Money::format($order->refunded_cents) }}</p>
<h2 class="h5">Tracking</h2>
<ol>@foreach ($order->events as $event)<li>{{ $event->status }} — {{ $event->created_at->toDateTimeString() }} @if ($event->note) ({{ $event->note }}) @endif</li>@endforeach</ol>
@can('manage', $order)
  @if (in_array($order->status, ['pending', 'packed']))
    <form method="post" action="{{ route('orders.cancel', $order) }}">@csrf<button class="btn btn-outline-danger">Cancel order</button></form>
  @endif
  @if ($order->status === 'delivered')
    <h2 class="h5 mt-4">Return items</h2>
    <p>{{ $order->policy->summary }}</p>
    <form method="post" action="{{ route('orders.returns', $order) }}" data-validate novalidate>@csrf
      @foreach ($order->items as $item)
        @if ($item->returnable() > 0)
        <div class="mb-3"><label class="form-label" for="return-{{ $item->id }}">Return of {{ $item->name }} (max {{ $item->returnable() }})</label>
          <input class="form-control quantity-input" id="return-{{ $item->id }}" name="quantities[{{ $item->id }}]" value="0" inputmode="numeric" data-rule="quantity-zero" aria-describedby="return-{{ $item->id }}-error">
          <p id="return-{{ $item->id }}-error" class="field-error text-danger small mb-0" hidden></p></div>
        @endif
      @endforeach
      <x-summary />
      <button class="btn btn-primary">Request return</button>
    </form>
  @endif
@endcan
@foreach ($order->returnRequests as $request)<p>Return #{{ $request->id }}: {{ $request->status }}, refund {{ \App\Support\Money::format($request->refund_cents) }}</p>@endforeach
@endsection
