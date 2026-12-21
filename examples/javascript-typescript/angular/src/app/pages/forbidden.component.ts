import { Component } from "@angular/core";
import { RouterLink } from "@angular/router";

@Component({
  selector: "app-forbidden",
  imports: [RouterLink],
  template: `
    <h1>403 — Not allowed</h1>
    <p>
      Your account cannot open that page.
      <a routerLink="/">Back to the catalog</a>
      .
    </p>
  `,
})
export class ForbiddenComponent {}
