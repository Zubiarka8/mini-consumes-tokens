import { Component, inject } from "@angular/core";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { validateLogin } from "../../../shared/validation.js";
import { Action } from "../core/action";
import { rejectIfInvalid } from "../core/api.service";
import { SessionService } from "../core/session.service";
import { FormFieldComponent } from "../shared/form-field.component";

@Component({
  selector: "app-login",
  imports: [FormFieldComponent, RouterLink],
  template: `
    <h1>Log in</h1>
    <form
      class="col-md-6"
      novalidate
      (submit)="login.run(); $event.preventDefault()"
    >
      @if (login.error()) {
        <p
          class="alert alert-danger"
          role="alert"
        >
          {{ login.error() }}
        </p>
      }
      <app-form-field
        id="login-email"
        label="Email"
        type="email"
        autocomplete="email"
        [error]="login.fieldError('email')"
        [(value)]="form.email"
        (edit)="login.clearField('email')"
      />
      <app-form-field
        id="login-password"
        label="Password"
        type="password"
        inputmode="numeric"
        autocomplete="current-password"
        [error]="login.fieldError('password')"
        [(value)]="form.password"
        (edit)="login.clearField('password')"
      />
      <button
        class="btn btn-primary"
        type="submit"
        [disabled]="login.busy()"
      >
        Log in
      </button>
      <p class="mt-3">
        No account?
        <a
          routerLink="/register"
          [queryParams]="route.snapshot.queryParams"
        >
          Register
        </a>
      </p>
    </form>
  `,
})
export class LoginComponent {
  private readonly session = inject(SessionService);
  private readonly router = inject(Router);
  protected readonly route = inject(ActivatedRoute);
  protected form = { email: "", password: "" };

  // Only same-site paths are accepted as a post-login destination.
  private safeNext(): string {
    const next = this.route.snapshot.queryParamMap.get("next") ?? "";
    return next.startsWith("/") && !next.startsWith("//") ? next : "/";
  }

  protected readonly login = new Action(async () => {
    rejectIfInvalid(validateLogin(this.form));
    try {
      await this.session.login(this.form);
    } catch (failure) {
      // Keep the email, drop the rejected password.
      this.form = { ...this.form, password: "" };
      throw failure;
    }
    await this.router.navigateByUrl(this.safeNext());
  });
}
