import { Component, inject } from "@angular/core";
import { Router } from "@angular/router";
import {
  PASSWORD_MAX,
  PASSWORD_MIN,
  validateRegistration,
} from "../../../shared/validation.js";
import { Action } from "../core/action";
import { rejectIfInvalid } from "../core/api.service";
import { SessionService } from "../core/session.service";
import { FormFieldComponent } from "../shared/form-field.component";

@Component({
  selector: "app-register",
  imports: [FormFieldComponent],
  template: `
    <h1>Create an account</h1>
    <form
      class="col-md-6"
      novalidate
      (submit)="register.run(); $event.preventDefault()"
    >
      @if (register.error()) {
        <p
          class="alert alert-danger"
          role="alert"
        >
          {{ register.error() }}
        </p>
      }
      <app-form-field
        id="register-name"
        label="Name"
        autocomplete="name"
        [error]="register.fieldError('name')"
        [(value)]="form.name"
        (edit)="register.clearField('name')"
      />
      <app-form-field
        id="register-email"
        label="Email"
        type="email"
        autocomplete="email"
        [error]="register.fieldError('email')"
        [(value)]="form.email"
        (edit)="register.clearField('email')"
      />
      <app-form-field
        id="register-password"
        label="Password"
        type="password"
        inputmode="numeric"
        autocomplete="new-password"
        [hint]="hint"
        [error]="register.fieldError('password')"
        [(value)]="form.password"
        (edit)="register.clearField('password')"
      />
      <button
        class="btn btn-primary"
        type="submit"
        [disabled]="register.busy()"
      >
        Register
      </button>
    </form>
  `,
})
export class RegisterComponent {
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  protected readonly hint = `${PASSWORD_MIN} to ${PASSWORD_MAX} digits (0-9). This local demo accepts digits only.`;
  protected form = { name: "", email: "", password: "" };

  protected readonly register = new Action(async () => {
    rejectIfInvalid(validateRegistration(this.form));
    await this.session.register(this.form);
    await this.router.navigate(["/account"]);
  });
}
