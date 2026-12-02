import { readFileSync } from "fs";
import * as path from "path";

// Globals: a constant, a mutable binding and a legacy `var`.
export const MAX_ITEMS = 16;
let requestCount: number = 0;
var legacyFlag = true;

// Functions with and without parameters and return types.
function ping() {
  requestCount += 1;
}

function greet(name: string, times = 1) {
  for (let i = 0; i < times; i++) {
    console.log(`hello ${name}`);
  }
}

function now(): Date {
  return new Date();
}

export function clamp(value: number, limit: number = 10): number {
  const bounded = Math.min(value, limit);
  return bounded;
}

function collect(...items: string[]): string[] {
  return items;
}

const square = (x: number): number => x * x;

async function load(file: string): Promise<string> {
  return readFileSync(path.join(".", file), "utf8");
}

// Interfaces, type aliases, enums and generics.
interface Shape {
  area(): number;
}

type Meters = number;

enum Direction {
  North,
  South,
}

function largest<T>(items: T[]): T | undefined {
  return items[0];
}

// Classes, superclasses and methods.
abstract class Animal implements Shape {
  static count = 0;
  #secret = "hidden";
  protected legs: number;

  constructor(public name: string, legs = 4) {
    this.legs = legs;
  }

  abstract speak(): string;

  describe(): string {
    const sound = this.speak();
    return `${this.name} says ${sound}`;
  }

  get label(): string {
    return this.name.toUpperCase();
  }

  area(): number {
    return 0;
  }
}

class Dog extends Animal {
  override speak(): string {
    return "woof";
  }

  fetch(item: string): void {
    ping();
    console.log(this.describe(), item);
  }
}

export function main(): void {
  const dog = new Dog("rex");
  dog.fetch("ball");
  greet(dog.name);
  console.log(clamp(5), now(), collect("a"), square(2), largest([1]), legacyFlag);
}
