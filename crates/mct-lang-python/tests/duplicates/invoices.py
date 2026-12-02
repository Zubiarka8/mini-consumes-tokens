def invoice_sum(lines):
    amount = 0
    for line in lines:
        if line.active:
            amount += line.cost * line.count
    return amount


def invoice_max(lines):
    best = 0
    for line in lines:
        if line.cost > best:
            best = line.cost
    return best


class Ledger:
    def volume(self, crates):
        litres = 0
        for crate in crates:
            if crate.open:
                litres += crate.size * crate.units
        return litres
