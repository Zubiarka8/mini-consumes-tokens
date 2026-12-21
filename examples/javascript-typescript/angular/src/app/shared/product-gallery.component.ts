import { Component, computed, inject, input } from "@angular/core";
import { ActivatedRoute, RouterLink } from "@angular/router";
import { toSignal } from "@angular/core/rxjs-interop";
import { ProductImageComponent } from "./product-image.component";
import type { ProductImage } from "./models";

@Component({
  selector: "app-product-gallery",
  imports: [ProductImageComponent, RouterLink],
  template: `
    <figure class="gallery">
      <app-product-image [image]="images()[index()]" />
      <figcaption>{{ images()[index()].alt_text }}</figcaption>
      @if (images().length > 1) {
        <nav aria-label="Photos">
          @for (image of images(); track image.path; let position = $index) {
            <a
              class="btn btn-outline-secondary"
              routerLink="."
              queryParamsHandling="merge"
              [queryParams]="{ image: position }"
              [attr.aria-current]="position === index() ? 'true' : null"
            >
              Photo {{ position + 1 }}
            </a>
          }
        </nav>
      }
    </figure>
  `,
})
export class ProductGalleryComponent {
  readonly images = input.required<ProductImage[]>();
  private readonly query = toSignal(inject(ActivatedRoute).queryParamMap);

  // ?image=N selects a photo with plain links; out-of-range values fall back to the first one.
  readonly index = computed(() => {
    const wanted = Number.parseInt(this.query()?.get("image") ?? "", 10);
    return wanted >= 0 && wanted < this.images().length ? wanted : 0;
  });
}
