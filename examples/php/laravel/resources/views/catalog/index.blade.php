@extends('layouts.app', ['title' => 'Catalog'])
@section('content')
<h1>Catalog</h1>
<form class="row g-2 mb-4" method="get" action="{{ route('catalog.index') }}" role="search">
  <div class="col-12 col-md-4"><label class="visually-hidden" for="q">Search</label><input class="form-control" id="q" name="q" value="{{ $filters['q'] ?? '' }}" placeholder="Search name or description"></div>
  <div class="col-6 col-md-2"><label class="visually-hidden" for="category">Category</label>
    <select class="form-select" id="category" name="category"><option value="">All categories</option>
      @foreach ($categories as $category)<option value="{{ $category->slug }}" @selected(($filters['category'] ?? '') === $category->slug)>{{ $category->name }}</option>@endforeach
    </select></div>
  <div class="col-6 col-md-2"><label class="visually-hidden" for="sort">Sort</label>
    <select class="form-select" id="sort" name="sort">
      @foreach (['name' => 'Name', 'price_asc' => 'Price: low to high', 'price_desc' => 'Price: high to low'] as $value => $label)<option value="{{ $value }}" @selected(($filters['sort'] ?? 'name') === $value)>{{ $label }}</option>@endforeach
    </select></div>
  <div class="col-6 col-md-2 d-flex align-items-center"><div class="form-check"><input class="form-check-input" type="checkbox" id="in_stock" name="in_stock" value="1" @checked($filters['in_stock'] ?? false)><label class="form-check-label" for="in_stock">In stock</label></div></div>
  <div class="col-6 col-md-2"><button class="btn btn-primary w-100">Filter</button></div>
</form>
@if ($products->isEmpty())
  <p class="alert alert-info">No products match your filters. <a href="{{ route('catalog.index') }}">Clear filters</a></p>
@endif
<div class="row row-cols-1 row-cols-sm-2 row-cols-lg-3 g-3">
  @foreach ($products as $product)
    <div class="col"><div class="card h-100">
      <a href="{{ route('catalog.show', $product) }}"><x-thumb :image="$product->images->first()" /></a>
      <div class="card-body">
        <h2 class="h5 card-title"><a href="{{ route('catalog.show', $product) }}">{{ $product->name }}</a></h2>
        <p class="card-text">{{ $product->description }}</p>
        <p class="fw-bold mb-1">{{ \App\Support\Money::format($product->price_cents) }}</p>
        @if ($product->members_only)<span class="badge text-bg-warning">Members only</span>@endif
        @if ($product->stock === 0)<span class="badge text-bg-secondary">Out of stock</span>@endif
      </div>
      <div class="card-footer"><x-favorite :product="$product" :on="in_array($product->id, $favoriteIds)" /></div>
    </div></div>
  @endforeach
</div>
<div class="mt-4">{{ $products->links('pagination::bootstrap-5') }}</div>
@endsection
