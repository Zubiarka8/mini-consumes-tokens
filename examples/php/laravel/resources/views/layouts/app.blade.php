<!doctype html>
<html lang="en" class="no-js">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{{ $title ?? 'Storefront' }} · Laravel Storefront</title>
  <script>document.documentElement.classList.remove('no-js')</script>
  <link rel="stylesheet" href="{{ asset('vendor/bootstrap-5.3.9/bootstrap.min.css') }}">
  <link rel="stylesheet" href="{{ asset('css/store.css') }}">
  <script src="{{ asset('js/store.js') }}" defer></script>
</head>
<body>
<nav class="navbar navbar-expand-lg navbar-dark bg-dark mb-4">
  <div class="container page">
    <a class="navbar-brand" href="{{ route('catalog.index') }}">Laravel Storefront</a>
    <button class="navbar-toggler" type="button" aria-controls="nav" aria-expanded="false" aria-label="Toggle navigation"><span class="navbar-toggler-icon"></span></button>
    <div class="collapse navbar-collapse" id="nav">
      <ul class="navbar-nav me-auto">
        <li class="nav-item"><a class="nav-link" href="{{ route('catalog.index') }}">Catalog</a></li>
        <li class="nav-item"><a class="nav-link" href="{{ route('membership.index') }}">Membership</a></li>
        <li class="nav-item"><a class="nav-link" href="{{ route('cart.show') }}">Cart</a></li>
        @auth
          <li class="nav-item"><a class="nav-link" href="{{ route('favorites.index') }}">Favorites</a></li>
          <li class="nav-item"><a class="nav-link" href="{{ route('orders.index') }}">Orders</a></li>
          @if (auth()->user()->hasRole('support', 'manager'))
            <li class="nav-item"><a class="nav-link" href="{{ route('admin.dashboard') }}">Admin</a></li>
          @endif
        @endauth
      </ul>
      <ul class="navbar-nav">
        @auth
          <li class="nav-item"><a class="nav-link" href="{{ route('profile.show') }}">{{ auth()->user()->name }}</a></li>
          <li class="nav-item"><form method="post" action="{{ route('logout') }}">@csrf<button class="btn btn-outline-light btn-sm mt-1">Log out</button></form></li>
        @else
          <li class="nav-item"><a class="nav-link" href="{{ route('login') }}">Log in</a></li>
          <li class="nav-item"><a class="nav-link" href="{{ route('register') }}">Register</a></li>
        @endauth
      </ul>
    </div>
  </div>
</nav>
<main class="container page pb-5">
  @if (session('status'))<div class="alert alert-success" role="status">{{ session('status') }}</div>@endif
  @yield('content')
</main>
</body>
</html>
