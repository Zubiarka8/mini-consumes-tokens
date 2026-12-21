@props(['image' => null])
@if ($image)
  <img class="product-img" src="{{ asset($image->path) }}" alt="{{ $image->alt_text }}" loading="lazy" data-fallback="{{ asset('img/placeholder.svg') }}">
@else
  <img class="product-img" src="{{ asset('img/placeholder.svg') }}" alt="No photo available">
@endif
