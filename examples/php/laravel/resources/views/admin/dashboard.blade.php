@extends('layouts.app', ['title' => 'Admin'])
@section('content')
<h1>Admin</h1>
<x-summary />
<form class="row g-2 mb-3" method="get" action="{{ route('admin.dashboard') }}">
  <div class="col-12 col-md-5"><label class="visually-hidden" for="q">Search</label><input class="form-control" id="q" name="q" value="{{ $filters['q'] ?? '' }}" placeholder="Order number or customer email"></div>
  <div class="col-8 col-md-4"><label class="visually-hidden" for="status">Status</label><select class="form-select" id="status" name="status"><option value="">Any status</option>
    @foreach (array_keys($transitions) as $status)<option @selected(($filters['status'] ?? '') === $status)>{{ $status }}</option>@endforeach</select></div>
  <div class="col-4 col-md-3"><button class="btn btn-primary w-100">Filter</button></div>
</form>
<h2 class="h4">Orders</h2>
<div class="table-responsive"><table class="table align-middle"><tbody>
@forelse ($orders as $order)
  <tr><td><a href="{{ route('orders.show', $order) }}">{{ $order->number }}</a></td><td>{{ $order->user->email }}</td><td>{{ $order->status }}</td>
  <td>@foreach (array_diff($transitions[$order->status], ['cancelled']) as $next)<form class="d-inline" method="post" action="{{ route('admin.shipment', $order) }}">@csrf<input type="hidden" name="status" value="{{ $next }}"><button class="btn btn-sm btn-outline-primary">Mark {{ $next }}</button></form>@endforeach</td></tr>
@empty<tr><td>No orders match.</td></tr>@endforelse
</tbody></table></div>
@if (auth()->user()->hasRole('manager'))
<h2 class="h4">Return requests</h2>
@forelse ($returns as $return)
  <form class="d-flex gap-2 mb-2" method="post" action="{{ route('admin.returns.decide', $return) }}">@csrf
    <span>{{ $return->order->number }}: refund {{ \App\Support\Money::format($return->refund_cents) }}</span>
    <button class="btn btn-sm btn-success" name="decision" value="approve">Approve</button><button class="btn btn-sm btn-outline-danger" name="decision" value="reject">Reject</button></form>
@empty<p>No pending returns.</p>@endforelse
<h2 class="h4">Stock</h2>
<div class="table-responsive"><table class="table align-middle"><tbody>
@foreach ($products as $product)
  <tr><td>{{ $product->name }}</td><td>{{ $product->stock }}</td><td><form class="d-flex gap-2" method="post" action="{{ route('admin.restock', $product) }}">@csrf
    <label class="visually-hidden" for="restock-{{ $product->id }}">Restock {{ $product->name }}</label><input class="form-control quantity-input" id="restock-{{ $product->id }}" name="quantity" value="10" inputmode="numeric"><button class="btn btn-sm btn-outline-primary">Restock</button></form></td></tr>
@endforeach</tbody></table></div>
@endif
@endsection
