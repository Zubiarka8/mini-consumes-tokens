@extends('layouts.app', ['title' => 'Register'])
@section('content')
<h1>Create an account</h1>
<form class="form-narrow" method="post" action="{{ route('register') }}" data-validate novalidate>@csrf
  <x-summary />
  <x-field name="name" label="Name" rule="required" noun="your name" autocomplete="name" />
  <x-field name="email" label="Email" type="email" rule="email" autocomplete="email" />
  <x-field name="password" label="Password" type="password" rule="password" inputmode="numeric" autocomplete="new-password" maxlength="64" />
  <p class="form-text mt-n2">8 to 64 digits (0-9) only. This is a local demo rule.</p>
  <x-field name="password_confirmation" label="Repeat password" type="password" rule="match" match="password" inputmode="numeric" autocomplete="new-password" maxlength="64" />
  <button class="btn btn-primary">Register</button>
</form>
@endsection
