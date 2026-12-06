"""Pure comparison rules, tested without a C compiler."""


def three_way(a, b):
    return (a > b) - (a < b)


def descending(a, b):
    return three_way(b, a)
