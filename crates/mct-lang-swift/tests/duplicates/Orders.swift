func orderTotal(_ items: [Item]) -> Int {
    var total = 0
    for item in items {
        if item.active {
            total += item.price * item.qty
        }
    }
    return total
}

func average(_ values: [Double]) -> Double {
    guard !values.isEmpty else {
        return 0
    }
    let sum = values.reduce(0, +)
    return sum / Double(values.count)
}

struct Cart {
    let parcels: [Parcel]

    init(parcels: [Parcel], limit: Int) {
        var kept: [Parcel] = []
        for parcel in parcels where parcel.mass < limit {
            kept.append(parcel)
        }
        self.parcels = kept
    }

    func weight() -> Int {
        var grams = 0
        for parcel in parcels {
            if parcel.shipped {
                grams += parcel.mass * parcel.units
            }
        }
        return grams
    }
}
