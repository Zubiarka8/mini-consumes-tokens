@extends('layouts.app', ['title' => 'Orders'])
@section('content')
<h1>Your orders</h1>
@if ($orders->isEmpty())<p class="alert alert-info">No orders yet. <a href="{{ route('catalog.index') }}">Start shopping</a></p>@endif
<div class="table-responsive"><table class="table"><tbody>
@foreach ($orders as $order)<tr><td><a href="{{ route('orders.show', $order) }}">{{ $order->number }}</a></td><td>{{ $order->status }}</td><td>{{ \App\Support\Money::format($order->total_cents) }}</td><td>{{ $order->created_at->toDateString() }}</td></tr>@endforeach
</tbody></table></div>
@endsection
