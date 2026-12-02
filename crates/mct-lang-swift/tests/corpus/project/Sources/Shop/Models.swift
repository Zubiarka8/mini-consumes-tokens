//
//  Models.swift - the value types every other file of the shop works with.
//
//  Money is stored in minor units (cents) so totals never drift; a Product
//  is identified by its SKU and carries a category and a list price.
//

import Foundation

public typealias SKU = String
public typealias Cents = Int

public let defaultCurrency = "EUR"
public var roundingIncrement: Cents = 1

// MARK: - Money

public struct Money: Equatable, Comparable, Hashable, CustomStringConvertible {
    public typealias Amount = Cents

    public let cents: Amount
    public let currency: String

    public init(cents: Amount, currency: String = defaultCurrency) {
        self.cents = cents
        self.currency = currency
    }

    public init?(parsing text: String, currency: String = defaultCurrency) {
        let trimmed = text.trimmingCharacters(in: .whitespaces)
        let parts = trimmed.split(separator: ".", omittingEmptySubsequences: false)
        guard parts.count <= 2, let whole = Int(parts[0]) else {
            return nil
        }
        var fraction = 0
        if parts.count == 2 {
            let digits = String(parts[1].prefix(2))
            guard let value = Int(digits) else {
                return nil
            }
            fraction = digits.count == 1 ? value * 10 : value
        }
        let sign = whole < 0 || trimmed.hasPrefix("-") ? -1 : 1
        self.init(cents: whole * 100 + sign * fraction, currency: currency)
    }

    public static var zero: Money {
        Money(cents: 0)
    }

    public var isNegative: Bool {
        cents < 0
    }

    public var description: String {
        let sign = cents < 0 ? "-" : ""
        let magnitude = abs(cents)
        let fraction = String(format: "%02d", magnitude % 100)
        return "\(sign)\(magnitude / 100).\(fraction) \(currency)"
    }

    public static func < (lhs: Money, rhs: Money) -> Bool {
        lhs.cents < rhs.cents
    }

    public static func + (lhs: Money, rhs: Money) -> Money {
        precondition(lhs.currency == rhs.currency, "currency mismatch")
        return Money(cents: lhs.cents + rhs.cents, currency: lhs.currency)
    }

    public static func - (lhs: Money, rhs: Money) -> Money {
        precondition(lhs.currency == rhs.currency, "currency mismatch")
        return Money(cents: lhs.cents - rhs.cents, currency: lhs.currency)
    }

    public func times(_ quantity: Int) -> Money {
        Money(cents: cents * quantity, currency: currency)
    }

    public func percent(_ rate: Double) -> Money {
        let raw = Double(cents) * rate / 100.0
        return Money(cents: roundToIncrement(Int(raw.rounded())), currency: currency)
    }

    public func clamped(to range: ClosedRange<Cents>) -> Money {
        Money(cents: min(max(cents, range.lowerBound), range.upperBound), currency: currency)
    }
}

public func roundToIncrement(_ cents: Cents) -> Cents {
    guard roundingIncrement > 1 else {
        return cents
    }
    let remainder = cents % roundingIncrement
    if remainder * 2 >= roundingIncrement {
        return cents - remainder + roundingIncrement
    }
    return cents - remainder
}

public func sum(_ amounts: [Money]) -> Money {
    amounts.reduce(Money.zero) { total, amount in total + amount }
}

// MARK: - Catalog values

public enum Category: String, CaseIterable, Codable {
    case grocery
    case household
    case electronics
    case clothing
    case books

    public var taxRate: Double {
        switch self {
        case .grocery, .books:
            return 4.0
        case .household:
            return 10.0
        case .electronics, .clothing:
            return 21.0
        }
    }

    public var label: String {
        rawValue.capitalized
    }
}

public enum Unit: Equatable {
    case piece
    case kilogram(grams: Int)
    case pack(of: Int)

    public func describe(quantity: Int) -> String {
        switch self {
        case .piece:
            return "\(quantity) pcs"
        case let .kilogram(grams):
            return "\(quantity * grams) g"
        case let .pack(count):
            return "\(quantity) x \(count)"
        }
    }
}

public protocol Identified {
    associatedtype Identifier: Hashable
    var id: Identifier { get }
}

public protocol Describable: CustomStringConvertible {
    var summary: String { get }
    func detailLines() -> [String]
}

extension Describable {
    public var description: String {
        summary
    }

    public func detailLines() -> [String] {
        [summary]
    }
}

public struct Product: Identified, Describable, Hashable {
    public let sku: SKU
    public var name: String
    public var category: Category
    public var listPrice: Money
    public var unit: Unit
    public var tags: Set<String>

    public init(sku: SKU, name: String, category: Category, listPrice: Money, unit: Unit = .piece) {
        self.sku = normalizeSKU(sku)
        self.name = name
        self.category = category
        self.listPrice = listPrice
        self.unit = unit
        self.tags = []
    }

    public var id: SKU {
        sku
    }

    public var priceWithTax: Money {
        listPrice + listPrice.percent(category.taxRate)
    }

    public var summary: String {
        "\(sku) \(name) (\(category.label)) \(listPrice)"
    }

    public func detailLines() -> [String] {
        var lines = [summary, "tax: \(category.taxRate)%", "with tax: \(priceWithTax)"]
        if !tags.isEmpty {
            lines.append("tags: " + tags.sorted().joined(separator: ", "))
        }
        return lines
    }

    public func matches(_ query: String) -> Bool {
        let needle = query.lowercased()
        if needle.isEmpty {
            return true
        }
        return name.lowercased().contains(needle)
            || sku.lowercased() == needle
            || tags.contains(needle)
    }

    public static func == (lhs: Product, rhs: Product) -> Bool {
        lhs.sku == rhs.sku
    }

    public func hash(into hasher: inout Hasher) {
        hasher.combine(sku)
    }
}

public func normalizeSKU(_ raw: String) -> SKU {
    raw.uppercased().filter { character in
        character.isLetter || character.isNumber || character == "-"
    }
}

public func isValidSKU(_ sku: SKU) -> Bool {
    let parts = sku.split(separator: "-")
    guard parts.count == 2 else {
        return false
    }
    return parts[0].count == 3 && parts[0].allSatisfy(\.isLetter)
        && parts[1].count >= 3 && parts[1].allSatisfy(\.isNumber)
}

// MARK: - Errors

public enum ShopError: Error, Equatable, CustomStringConvertible {
    case unknownProduct(SKU)
    case invalidSKU(String)
    case insufficientStock(SKU, requested: Int, available: Int)
    case orderClosed(Int)
    case emptyOrder
    case paymentDeclined(reason: String)

    public var description: String {
        switch self {
        case let .unknownProduct(sku):
            return "unknown product \(sku)"
        case let .invalidSKU(raw):
            return "invalid SKU \(raw)"
        case let .insufficientStock(sku, requested, available):
            return "only \(available) of \(sku) left, \(requested) requested"
        case let .orderClosed(number):
            return "order \(number) is closed"
        case .emptyOrder:
            return "the order has no lines"
        case let .paymentDeclined(reason):
            return "payment declined: \(reason)"
        }
    }

    public var exitCode: Int32 {
        switch self {
        case .unknownProduct, .invalidSKU:
            return 65
        case .insufficientStock, .emptyOrder:
            return 66
        case .orderClosed, .paymentDeclined:
            return 67
        }
    }
}

// MARK: - Dates

public struct BusinessDay: Comparable, Hashable {
    public let year: Int
    public let month: Int
    public let day: Int

    public init(year: Int, month: Int, day: Int) {
        self.year = year
        self.month = month
        self.day = day
    }

    public init(date: Date, calendar: Calendar = .current) {
        let parts = calendar.dateComponents([.year, .month, .day], from: date)
        self.init(year: parts.year ?? 1970, month: parts.month ?? 1, day: parts.day ?? 1)
    }

    public var key: String {
        String(format: "%04d-%02d-%02d", year, month, day)
    }

    public static func < (lhs: BusinessDay, rhs: BusinessDay) -> Bool {
        (lhs.year, lhs.month, lhs.day) < (rhs.year, rhs.month, rhs.day)
    }
}

public func parseBusinessDay(_ text: String) -> BusinessDay? {
    let parts = text.split(separator: "-").compactMap { Int($0) }
    guard parts.count == 3, (1...12).contains(parts[1]), (1...31).contains(parts[2]) else {
        return nil
    }
    return BusinessDay(year: parts[0], month: parts[1], day: parts[2])
}
