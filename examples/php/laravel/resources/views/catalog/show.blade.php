@extends('layouts.app', ['title' => $product->name])
@section('content')
<div class="row g-4">
  <div class="col-12 col-md-6">
    <x-thumb :image="$product->images->first()" />
    <div class="row g-2 mt-1">@foreach ($product->images->skip(1) as $image)<div class="col-4"><x-thumb :image="$image" /></div>@endforeach</div>
  </div>
  <div class="col-12 col-md-6">
    <h1>{{ $product->name }}</h1>
    <p class="text-muted">{{ $product->category->name }}</p>
    <p>{{ $product->description }}</p>
    <p class="h4">{{ \App\Support\Money::format($product->price_cents) }}</p>
    <p>{{ $product->stock > 0 ? "{$product->stock} in stock" : 'Out of stock' }} @if ($product->members_only)<span class="badge text-bg-warning">Members only</span>@endif</p>
    @if ($product->stock > 0)
      <form method="post" action="{{ route('cart.store', $product) }}" data-validate novalidate>@csrf
        <x-summary />
        <x-field name="quantity" id="quantity" label="Quantity" rule="quantity" inputmode="numeric" value="1" noun="a quantity" />
        <button class="btn btn-primary">Add to cart</button>
      </form>
    @endif
    <div class="mt-3"><x-favorite :product="$product" :on="$isFavorite" /></div>
  </div>
</div>
@endsection
