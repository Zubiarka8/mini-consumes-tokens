import { Component, input, linkedSignal } from "@angular/core";
import type { ProductImage } from "./models";

const PLACEHOLDER = "/icon.svg";

@Component({
  selector: "app-product-image",
  template: `
    <img
      [src]="src()"
      [alt]="image().alt_text"
      (error)="src.set(placeholder)"
    />
  `,
  // Scales inside any container, so card and gallery photos never overflow narrow screens.
  styles: `
    :host {
      display: block;
    }
    img {
      display: block;
      width: 100%;
      height: auto;
      aspect-ratio: 4 / 3;
      object-fit: cover;
    }
  `,
})
export class ProductImageComponent {
  readonly image = input.required<ProductImage>();
  readonly placeholder = PLACEHOLDER;
  readonly src = linkedSignal(() => this.image().path);
}
