@extends('layouts.app', ['title' => 'Log in'])
@section('content')
<h1>Log in</h1>
<form class="form-narrow" method="post" action="{{ route('login') }}" data-validate novalidate>@csrf
  <x-summary />
  <x-field name="email" label="Email" type="email" rule="email" autocomplete="email" />
  <x-field name="password" label="Password" type="password" rule="login-password" autocomplete="current-password" />
  <button class="btn btn-primary">Log in</button>
</form>
@endsection
