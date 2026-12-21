@extends('layouts.app', ['title' => 'Not found'])
@section('content')
  <h1>404 · Page not found</h1>
  <p>We could not find what you were looking for.</p>
  <a class="btn btn-primary" href="{{ route('catalog.index') }}">Back to the catalog</a>
@endsection
