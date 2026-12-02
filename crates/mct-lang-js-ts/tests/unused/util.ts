export interface Shape {
  area(): number;
}

export interface UnusedShape {
  perimeter(): number;
}

export type Meters = number;

export type UnusedAlias = string;

export class Square implements Shape {
  constructor(private side: Meters) {}
  area(): number {
    return this.side * this.side;
  }
}

export class UnusedService {}

export enum Mode {
  On,
  Off,
}

export enum UnusedMode {
  Up,
}

export function usedHelper(n: number): number {
  return sameFileHelper(n);
}

function sameFileHelper(n: number): number {
  return n + 1;
}

export function unusedHelper(): void {}

function unusedPrivate(): void {}
