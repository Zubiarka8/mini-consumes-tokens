@props(['product', 'on' => false])
@auth
  <form method="post" action="{{ route($on ? 'favorites.destroy' : 'favorites.store', $product) }}">@csrf @if ($on) @method('DELETE') @endif
    <button class="btn btn-sm btn-outline-secondary" aria-pressed="{{ $on ? 'true' : 'false' }}">{{ $on ? '♥ Remove favorite' : '♡ Add favorite' }}</button>
  </form>
@else
  <a class="btn btn-sm btn-outline-secondary" href="{{ route('login') }}">Log in to favorite</a>
@endauth
