export function orderTotal(items: Item[]): number {
  let total = 0;
  for (const item of items) {
    if (item.active) {
      total += item.price * item.qty;
    }
  }
  return total;
}

export function invoiceSum(lines: Line[]): number {
  let amount = 0;
  for (const line of lines) {
    if (line.active) {
      amount += line.cost * line.count;
    }
  }
  return amount;
}

export function average(values: number[]): number {
  if (values.length === 0) {
    return 0;
  }
  const sum = values.reduce((a, b) => a + b, 0);
  return sum / values.length;
}

export class Cart {
  weight(parcels: Parcel[]): number {
    let grams = 0;
    for (const parcel of parcels) {
      if (parcel.shipped) {
        grams += parcel.mass * parcel.units;
      }
    }
    return grams;
  }
}

export class Ledger {
  volume(crates: Crate[]): number {
    let litres = 0;
    for (const crate of crates) {
      if (crate.open) {
        litres += crate.size * crate.units;
      }
    }
    return litres;
  }
}
