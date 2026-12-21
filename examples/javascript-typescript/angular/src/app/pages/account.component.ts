import { Component, inject } from "@angular/core";
import { DatePipe } from "@angular/common";
import { nameError, validateAddress } from "../../../shared/validation.js";
import { Action, loadResource } from "../core/action";
import { ApiService, rejectIfInvalid } from "../core/api.service";
import { SessionService } from "../core/session.service";
import { FormFieldComponent } from "../shared/form-field.component";
import { StatusComponent } from "../shared/status.component";

interface Address {
  id: number;
  label: string;
  full_name: string;
  line1: string;
  city: string;
  postal_code: string;
  country: string;
  is_default: boolean;
}

const blank = () => ({
  label: "",
  full_name: "",
  line1: "",
  city: "",
  postal_code: "",
  country: "ES",
  is_default: false,
});

@Component({
  selector: "app-account",
  imports: [DatePipe, FormFieldComponent, StatusComponent],
  template: `
    <h1>Your account</h1>
    <form
      class="col-md-6 mb-4"
      novalidate
      (submit)="profile.run(); $event.preventDefault()"
    >
      <app-form-field
        id="profile-name"
        label="Name"
        [error]="profile.fieldError('name')"
        [(value)]="name"
        (edit)="profile.clearField('name')"
      />
      <p class="text-body-secondary">
        {{ session.user()?.email }} · {{ session.user()?.role }}
      </p>
      @if (profile.error()) {
        <p
          class="alert alert-danger"
          role="alert"
        >
          {{ profile.error() }}
        </p>
      }
      <button
        class="btn btn-primary"
        type="submit"
      >
        Save
      </button>
    </form>
    @if (profile.message()) {
      <p
        class="alert alert-success"
        role="status"
      >
        {{ profile.message() }}
      </p>
    }
    @if (session.membership(); as membership) {
      <p>
        Member: {{ membership.name }} until
        {{ membership.expires_at | date: "mediumDate" }}
      </p>
    }

    <h2>Addresses</h2>
    @let list = addresses.data();
    <app-status
      [loading]="addresses.loading() && !list"
      [error]="addresses.error() ?? changeAddress.error()"
      [empty]="list && !list.length ? 'No addresses yet.' : ''"
    />
    @if (list?.length) {
      <ul class="list-group mb-4">
        @for (address of list; track address.id) {
          <li
            class="list-group-item d-flex flex-wrap gap-2 justify-content-between"
          >
            <span>
              <strong>{{ address.label }}</strong>
              : {{ address.full_name }}, {{ address.line1 }},
              {{ address.postal_code }} {{ address.city }},
              {{ address.country }}
            </span>
            <span class="d-flex gap-2">
              @if (address.is_default) {
                <span class="badge text-bg-primary align-self-center">
                  Default
                </span>
              } @else {
                <button
                  class="btn btn-outline-secondary"
                  type="button"
                  (click)="changeAddress.run(address, false)"
                >
                  Make default
                </button>
              }
              <button
                class="btn btn-outline-danger"
                type="button"
                (click)="changeAddress.run(address, true)"
              >
                Remove
              </button>
            </span>
          </li>
        }
      </ul>
    }

    <h3>Add an address</h3>
    <form
      class="col-md-6"
      novalidate
      (submit)="addAddress.run(); $event.preventDefault()"
    >
      @for (field of fields; track field.key) {
        <app-form-field
          [id]="'address-' + field.key"
          [label]="field.label"
          [error]="addAddress.fieldError(field.key)"
          [value]="draft[field.key]"
          (valueChange)="draft[field.key] = $event"
          (edit)="addAddress.clearField(field.key)"
        />
      }
      <div class="form-check mb-3">
        <input
          class="form-check-input"
          id="address-is_default"
          type="checkbox"
          [checked]="draft.is_default"
          (change)="draft.is_default = $any($event.target).checked"
        />
        <label
          class="form-check-label"
          for="address-is_default"
        >
          Make this my default address
        </label>
      </div>
      @if (addAddress.error()) {
        <p
          class="alert alert-danger"
          role="alert"
        >
          {{ addAddress.error() }}
        </p>
      }
      @if (addAddress.message()) {
        <p
          class="alert alert-success"
          role="status"
        >
          {{ addAddress.message() }}
        </p>
      }
      <button
        class="btn btn-primary"
        type="submit"
      >
        Add address
      </button>
    </form>
  `,
})
export class AccountComponent {
  private readonly api = inject(ApiService);
  protected readonly session = inject(SessionService);
  protected name = this.session.user()?.name ?? "";
  protected draft: Record<string, any> = blank();
  protected readonly fields = [
    { key: "label", label: "Label" },
    { key: "full_name", label: "Full name" },
    { key: "line1", label: "Street" },
    { key: "city", label: "City" },
    { key: "postal_code", label: "Postal code" },
    { key: "country", label: "Country" },
  ];
  protected readonly addresses = loadResource(() =>
    this.api.request<Address[]>("/addresses"),
  );

  protected readonly profile = new Action(async () => {
    const invalid = nameError(this.name);
    rejectIfInvalid(invalid ? { name: invalid } : {});
    const saved = await this.api.request("/profile", {
      method: "PUT",
      body: { name: this.name },
    });
    this.session.apply({ ...saved, membership: this.session.membership() });
    return "Profile saved.";
  });

  protected readonly addAddress = new Action(async () => {
    rejectIfInvalid(validateAddress(this.draft));
    await this.api.request("/addresses", { method: "POST", body: this.draft });
    this.draft = blank();
    await this.addresses.reload();
    return "Address added.";
  });

  protected readonly changeAddress = new Action(
    async (address: Address, removing: boolean) => {
      await this.api.request(
        `/addresses/${address.id}`,
        removing
          ? { method: "DELETE" }
          : { method: "PUT", body: { ...address, is_default: true } },
      );
      await this.addresses.reload();
    },
  );
}
