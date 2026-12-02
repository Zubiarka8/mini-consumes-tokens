def order_total(items):
    total = 0
    for item in items:
        if item.active:
            total += item.price * item.qty
    return total


def average(values):
    if not values:
        return 0
    count = len(values)
    return sum(values) / count


class Cart:
    def weight(self, parcels):
        grams = 0
        for parcel in parcels:
            if parcel.shipped:
                grams += parcel.mass * parcel.units
        return grams
