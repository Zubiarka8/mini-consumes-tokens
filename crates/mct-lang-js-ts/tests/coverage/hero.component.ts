import { Component } from "@angular/core";

@Component({
  selector: "app-hero",
  templateUrl: "./hero.component.html",
})
export class HeroComponent {
  name = "Windstorm";

  rename(next: string): void {
    this.name = next;
  }
}
