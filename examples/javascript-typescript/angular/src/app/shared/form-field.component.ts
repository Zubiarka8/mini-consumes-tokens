import { Component, input, model, output } from "@angular/core";

/** A labelled input with its own error text: aria-invalid and aria-describedby point at it. */
@Component({
  selector: "app-form-field",
  templateUrl: "./form-field.component.html",
})
export class FormFieldComponent {
  readonly id = input.required<string>();
  readonly label = input.required<string>();
  readonly error = input("");
  readonly hint = input("");
  readonly type = input("text");
  readonly inputmode = input<string | null>(null);
  readonly autocomplete = input<string | null>(null);
  readonly max = input<number | string | null>(null);
  readonly disabled = input(false);
  readonly value = model("");
  readonly edit = output<void>();

  describedBy(): string | null {
    const ids = [
      this.hint() && `${this.id()}-hint`,
      this.error() && `${this.id()}-error`,
    ];
    return ids.filter(Boolean).join(" ") || null;
  }

  onInput(event: Event): void {
    this.value.set((event.target as HTMLInputElement).value);
    this.edit.emit();
  }
}
