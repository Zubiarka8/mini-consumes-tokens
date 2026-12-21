@extends('layouts.app', ['title' => 'Favorites'])
@section('content')
<h1>Favorites</h1>
@if ($products->isEmpty())<p class="alert alert-info">You have no favorites yet. <a href="{{ route('catalog.index') }}">Browse the catalog</a></p>@endif
<div class="row row-cols-1 row-cols-sm-2 row-cols-lg-3 g-3">
  @foreach ($products as $product)
    <div class="col"><div class="card h-100"><a href="{{ route('catalog.show', $product) }}"><x-thumb :image="$product->images->first()" /></a>
      <div class="card-body"><h2 class="h5"><a href="{{ route('catalog.show', $product) }}">{{ $product->name }}</a></h2></div>
      <div class="card-footer"><x-favorite :product="$product" :on="true" /></div></div></div>
  @endforeach
</div>
@endsection
