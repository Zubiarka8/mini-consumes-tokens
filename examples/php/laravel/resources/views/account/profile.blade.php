@extends('layouts.app', ['title' => 'Profile'])
@section('content')
<h1>{{ $user->name }}</h1>
<p>{{ $user->email }} · {{ $user->role }} @if ($user->activeMembership()) · {{ $user->membership->plan->name }} member @endif</p>
<x-summary />
<h2 class="h4">Addresses</h2>
<ul class="list-group mb-3">@forelse ($user->addresses as $address)
  <li class="list-group-item d-flex justify-content-between align-items-center"><span>{{ $address->label }}: {{ $address->oneLine() }} @if ($address->is_default)<span class="badge text-bg-success">Default</span>@endif</span>
  @unless ($address->is_default)<form method="post" action="{{ route('addresses.default', $address) }}">@csrf @method('PUT')<button class="btn btn-sm btn-outline-primary">Make default</button></form>@endunless</li>
@empty<li class="list-group-item">No addresses yet.</li>@endforelse</ul>
<form class="form-narrow" method="post" action="{{ route('addresses.store') }}" data-validate novalidate>@csrf
  <x-field name="label" label="Label" rule="required" noun="a label" />
  <x-field name="recipient" label="Recipient" rule="required" noun="a recipient" />
  <x-field name="line1" label="Street address" rule="required" noun="a street address" />
  <x-field name="city" label="City" rule="required" noun="a city" />
  <x-field name="postal_code" label="Postal code" rule="required" noun="a postal code" />
  <button class="btn btn-primary">Add address</button>
</form>
<h2 class="h4 mt-4">Change password</h2>
<form class="form-narrow" method="post" action="{{ route('profile.password') }}" data-validate novalidate>@csrf @method('PUT')
  <x-field name="password" label="New password" type="password" rule="password" inputmode="numeric" autocomplete="new-password" maxlength="64" />
  <x-field name="password_confirmation" label="Repeat password" type="password" rule="match" match="password" inputmode="numeric" autocomplete="new-password" maxlength="64" />
  <button class="btn btn-primary">Change password</button>
</form>
@endsection
