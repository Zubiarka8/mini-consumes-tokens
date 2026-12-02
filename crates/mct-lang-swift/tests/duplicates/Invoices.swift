func invoiceSum(_ lines: [Line]) -> Int {
    var amount = 0
    for line in lines {
        if line.active {
            amount += line.cost * line.count
        }
    }
    return amount
}

final class Ledger {
    let crates: [Crate]

    init(crates: [Crate], limit: Int) {
        var kept: [Crate] = []
        for crate in crates where crate.size < limit {
            kept.append(crate)
        }
        self.crates = kept
    }

    func volume() -> Int {
        var litres = 0
        for crate in crates {
            if crate.open {
                litres += crate.size * crate.units
            }
        }
        return litres
    }
}
