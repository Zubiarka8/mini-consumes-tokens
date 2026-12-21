<div id="form-summary" class="alert alert-danger" role="alert" @if (! $errors->any()) hidden @endif>
  <strong>Please fix the following:</strong>
  <ul class="mb-0">@foreach ($errors->getMessages() as $name => $messages)<li data-for="{{ $name }}">{{ $messages[0] }}</li>@endforeach</ul>
</div>
