@props(['name', 'label', 'type' => 'text', 'rule' => '', 'inputmode' => null, 'autocomplete' => null, 'match' => null, 'maxlength' => null, 'noun' => null, 'id' => null, 'value' => null])
@php($id ??= $name)
<div class="mb-3">
  <label class="form-label" for="{{ $id }}">{{ $label }}</label>
  <input class="form-control @error($name) is-invalid @enderror" id="{{ $id }}" name="{{ $name }}" type="{{ $type }}"
    @if ($type !== 'password') value="{{ old($name, $value) }}" @endif
    @if ($inputmode) inputmode="{{ $inputmode }}" @endif @if ($autocomplete) autocomplete="{{ $autocomplete }}" @endif
    @if ($maxlength) maxlength="{{ $maxlength }}" @endif
    data-rule="{{ $rule }}" data-noun="{{ $noun ?? strtolower($label) }}" @if ($match) data-match="{{ $match }}" @endif
    aria-describedby="{{ $id }}-error" @error($name) aria-invalid="true" @enderror>
  <p id="{{ $id }}-error" class="field-error text-danger small mb-0" @unless ($errors->has($name)) hidden @endunless>{{ $errors->first($name) }}</p>
</div>
