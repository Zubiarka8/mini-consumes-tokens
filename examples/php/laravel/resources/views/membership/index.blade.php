@extends('layouts.app', ['title' => 'Membership'])
@section('content')
<h1>Membership</h1>
<x-summary />
@if ($current)<p class="alert alert-success">You are a {{ $current->plan->name }} member until {{ $current->expires_at->toDateString() }}.</p>@endif
<div class="row g-3">@foreach ($plans as $plan)
  <div class="col-12 col-md-6"><div class="card h-100"><div class="card-body">
    <h2 class="h4">{{ $plan->name }} · {{ \App\Support\Money::format($plan->monthly_fee_cents) }}/month</h2>
    <p>{{ $plan->discount_percent }}% off every order @if ($plan->free_shipping)· free shipping @endif· members-only products and coupons</p>
    @auth
    <form method="post" action="{{ route('membership.join', $plan) }}" data-validate novalidate>@csrf
      <x-field name="card" :id="'card-'.$plan->id" label="Card number" rule="card" inputmode="numeric" maxlength="19" />
      <button class="btn btn-primary">Join {{ $plan->name }}</button></form>
    @else<a class="btn btn-primary" href="{{ route('login') }}">Log in to join</a>@endauth
  </div></div></div>@endforeach</div>
@endsection
