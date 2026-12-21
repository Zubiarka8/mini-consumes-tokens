@extends('layouts.app', ['title' => 'Checkout'])
@section('content')
<h1>Checkout</h1>
<ul class="list-group mb-3">@foreach ($lines as $line)<li class="list-group-item d-flex justify-content-between"><span>{{ $line['quantity'] }} × {{ $line['product']->name }}</span><span>{{ \App\Support\Money::format($line['product']->price_cents * $line['quantity']) }}</span></li>@endforeach
  <li class="list-group-item d-flex justify-content-between"><strong>Total (before coupon)</strong><strong>{{ \App\Support\Money::format($quote['total']) }}</strong></li></ul>
@if ($addresses->isEmpty())
  <p class="alert alert-warning">Add a delivery address in your <a href="{{ route('profile.show') }}">profile</a> first.</p>
@else
<form class="form-narrow" method="post" action="{{ route('checkout.store') }}" data-validate novalidate>@csrf
  <x-summary />
  <input type="hidden" name="idempotency_key" value="{{ $idempotencyKey }}">
  <div class="mb-3"><label class="form-label" for="address_id">Delivery address</label>
    <select class="form-select @error('address_id') is-invalid @enderror" id="address_id" name="address_id" aria-describedby="address_id-error" @error('address_id') aria-invalid="true" @enderror>
      @foreach ($addresses as $address)<option value="{{ $address->id }}" @selected(old('address_id') == $address->id)>{{ $address->label }}: {{ $address->oneLine() }}</option>@endforeach
    </select><p id="address_id-error" class="field-error text-danger small mb-0" @unless ($errors->has('address_id')) hidden @endunless>{{ $errors->first('address_id') }}</p></div>
  <x-field name="coupon" label="Coupon code (optional)" maxlength="40" />
  <x-field name="card" label="Card number" rule="card" inputmode="numeric" autocomplete="cc-number" maxlength="19" />
  <p class="form-text">Simulated payment. Use 4242 4242 4242 4242; 4000 0000 0000 0002 is declined.</p>
  <button class="btn btn-primary">Place order</button>
</form>
@endif
@endsection
