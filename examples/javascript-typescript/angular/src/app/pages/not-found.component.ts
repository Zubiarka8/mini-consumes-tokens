import { Component } from "@angular/core";
import { RouterLink } from "@angular/router";

@Component({
  selector: "app-not-found",
  imports: [RouterLink],
  template: `
    <h1>404 — Page not found</h1>
    <p>
      That page does not exist.
      <a routerLink="/">Back to the catalog</a>
      .
    </p>
  `,
})
export class NotFoundComponent {}
