import { Mode, Square, usedHelper } from "./util";
import { Button } from "./Button";

export function main(): void {
  console.log(new Square(2).area(), usedHelper(1), Mode.On, Button);
}

main();
