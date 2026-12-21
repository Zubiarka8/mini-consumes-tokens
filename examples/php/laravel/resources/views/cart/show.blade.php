@extends('layouts.app', ['title' => 'Cart'])
@section('content')
<h1>Your cart</h1>
<x-summary />
@if ($lines->isEmpty())
  <p class="alert alert-info">Your cart is empty. <a href="{{ route('catalog.index') }}">Browse the catalog</a></p>
@else
  <div class="table-responsive"><table class="table align-middle">
    <thead><tr><th>Product</th><th>Price</th><th>Quantity</th><th></th></tr></thead>
    <tbody>
    @foreach ($lines as $line)
      <tr>
        <td><a href="{{ route('catalog.show', $line['product']) }}">{{ $line['product']->name }}</a></td>
        <td>{{ \App\Support\Money::format($line['product']->price_cents) }}</td>
        <td><form class="d-flex gap-2" method="post" action="{{ route('cart.update', $line['product']) }}">@csrf @method('PUT')
          <label class="visually-hidden" for="q-{{ $line['product']->id }}">Quantity of {{ $line['product']->name }}</label>
          <input class="form-control quantity-input" id="q-{{ $line['product']->id }}" name="quantity" value="{{ $line['quantity'] }}" inputmode="numeric">
          <button class="btn btn-outline-primary btn-sm">Update</button></form></td>
        <td><form method="post" action="{{ route('cart.destroy', $line['product']) }}">@csrf @method('DELETE')<button class="btn btn-outline-danger btn-sm">Remove</button></form></td>
      </tr>
    @endforeach
    </tbody></table></div>
  <dl class="summary-list row"><dt class="col-6">Subtotal</dt><dd class="col-6">{{ \App\Support\Money::format($quote['subtotal']) }}</dd>
    <dt class="col-6">Member discount</dt><dd class="col-6">−{{ \App\Support\Money::format($quote['discount']) }}</dd>
    <dt class="col-6">Shipping</dt><dd class="col-6">{{ \App\Support\Money::format($quote['shipping']) }}</dd>
    <dt class="col-6">Total</dt><dd class="col-6 fw-bold">{{ \App\Support\Money::format($quote['total']) }}</dd></dl>
  <div class="d-flex gap-2">
    <a class="btn btn-primary" href="{{ route('checkout.create') }}">Checkout</a>
    <form method="post" action="{{ route('cart.empty') }}">@csrf<button class="btn btn-outline-secondary">Empty cart</button></form>
  </div>
@endif
@endsection
