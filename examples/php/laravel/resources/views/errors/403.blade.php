@extends('layouts.app', ['title' => 'Not allowed'])
@section('content')
  <h1>403 · Not allowed</h1>
  <p>You do not have permission to see this page.</p>
  <a class="btn btn-primary" href="{{ route('catalog.index') }}">Back to the catalog</a>
@endsection
