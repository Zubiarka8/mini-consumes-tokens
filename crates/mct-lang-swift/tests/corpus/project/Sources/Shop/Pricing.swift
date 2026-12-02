//
//  Pricing.swift - discounts, coupons and the price of a basket.
//
//  A PricingEngine applies every active rule to a basket of lines and
//  explains each adjustment, so a receipt can show why a total changed.
//  Rules are values conforming to DiscountRule; coupons wrap a rule with a
//  code and a usage limit.
//

import Foundation

public struct BasketLine: Hashable {
    public let product: Product
    public var quantity: Int

    public init(product: Product, quantity: Int) {
        self.product = product
        self.quantity = quantity
    }

    public var subtotal: Money {
        product.listPrice.times(quantity)
    }
}

public struct Adjustment: Equatable, CustomStringConvertible {
    public let label: String
    public let amount: Money

    public var description: String {
        "\(label): -\(amount)"
    }
}

public protocol DiscountRule {
    var label: String { get }
    func isActive(on day: BusinessDay) -> Bool
    func discount(for lines: [BasketLine]) -> Money
}

extension DiscountRule {
    public func isActive(on day: BusinessDay) -> Bool {
        true
    }
}

public struct PercentOffCategory: DiscountRule {
    public let category: Category
    public let rate: Double

    public var label: String {
        "\(Int(rate))% off \(category.label)"
    }

    public func discount(for lines: [BasketLine]) -> Money {
        let matching = lines.filter { line in line.product.category == category }
        return sum(matching.map { line in line.subtotal.percent(rate) })
    }
}

public struct BuyXGetY: DiscountRule {
    public let sku: SKU
    public let buy: Int
    public let free: Int

    public var label: String {
        "buy \(buy) get \(free) free on \(sku)"
    }

    public func discount(for lines: [BasketLine]) -> Money {
        guard let line = lines.first(where: { line in line.product.sku == sku }) else {
            return .zero
        }
        let groups = line.quantity / (buy + free)
        return line.product.listPrice.times(groups * free)
    }
}

public struct SeasonalSale: DiscountRule {
    public let label: String
    public let from: BusinessDay
    public let until: BusinessDay
    public let rate: Double

    public func isActive(on day: BusinessDay) -> Bool {
        from <= day && day <= until
    }

    public func discount(for lines: [BasketLine]) -> Money {
        sum(lines.map(\.subtotal)).percent(rate)
    }
}

public struct ThresholdDiscount: DiscountRule {
    public let minimum: Money
    public let off: Money

    public var label: String {
        "\(off) off orders over \(minimum)"
    }

    public func discount(for lines: [BasketLine]) -> Money {
        sum(lines.map(\.subtotal)) >= minimum ? off : .zero
    }
}

public final class Coupon {
    public let code: String
    public let rule: DiscountRule
    public let maxUses: Int
    public private(set) var uses: Int = 0

    public init(code: String, rule: DiscountRule, maxUses: Int = 1) {
        self.code = code.uppercased()
        self.rule = rule
        self.maxUses = maxUses
    }

    public var isExhausted: Bool {
        uses >= maxUses
    }

    public func redeem() -> Bool {
        guard !isExhausted else {
            return false
        }
        uses += 1
        return true
    }
}

public struct Quote: CustomStringConvertible {
    public let lines: [BasketLine]
    public let adjustments: [Adjustment]
    public let tax: Money

    public var subtotal: Money {
        sum(lines.map(\.subtotal))
    }

    public var discountTotal: Money {
        sum(adjustments.map(\.amount))
    }

    public var total: Money {
        let net = subtotal - discountTotal
        return (net.isNegative ? Money.zero : net) + tax
    }

    public var description: String {
        var out = lines.map { line in
            "\(line.quantity) x \(line.product.name)  \(line.subtotal)"
        }
        out.append(contentsOf: adjustments.map(\.description))
        out.append("tax: \(tax)")
        out.append("total: \(total)")
        return out.joined(separator: "\n")
    }
}

public final class PricingEngine {
    public private(set) var rules: [DiscountRule] = []
    private var coupons: [String: Coupon] = [:]
    public var maxDiscountRate: Double = 50

    public init(rules: [DiscountRule] = []) {
        self.rules = rules
    }

    public func add(_ rule: DiscountRule) {
        rules.append(rule)
    }

    public func addCoupon(_ coupon: Coupon) {
        coupons[coupon.code] = coupon
    }

    public func coupon(_ code: String) -> Coupon? {
        coupons[code.uppercased()]
    }

    public func quote(_ lines: [BasketLine], on day: BusinessDay, couponCode: String? = nil) -> Quote {
        var adjustments = activeRules(on: day).compactMap { rule in
            adjustment(rule, lines: lines)
        }
        if let code = couponCode, let coupon = coupon(code), !coupon.isExhausted,
           let extra = adjustment(coupon.rule, lines: lines) {
            adjustments.append(Adjustment(label: "coupon \(coupon.code)", amount: extra.amount))
        }
        let capped = cap(adjustments, subtotal: sum(lines.map(\.subtotal)))
        return Quote(lines: lines, adjustments: capped, tax: tax(on: lines, after: capped))
    }

    public func activeRules(on day: BusinessDay) -> [DiscountRule] {
        rules.filter { rule in rule.isActive(on: day) }
    }

    private func adjustment(_ rule: DiscountRule, lines: [BasketLine]) -> Adjustment? {
        let amount = rule.discount(for: lines)
        guard amount.cents > 0 else {
            return nil
        }
        return Adjustment(label: rule.label, amount: amount)
    }

    /// Never discount more than `maxDiscountRate` percent of the subtotal:
    /// the last adjustments are trimmed first.
    private func cap(_ adjustments: [Adjustment], subtotal: Money) -> [Adjustment] {
        var budget = subtotal.percent(maxDiscountRate)
        var kept: [Adjustment] = []
        for adjustment in adjustments {
            guard budget.cents > 0 else {
                break
            }
            let amount = adjustment.amount.clamped(to: 0...budget.cents)
            kept.append(Adjustment(label: adjustment.label, amount: amount))
            budget = budget - amount
        }
        return kept
    }

    /// Tax is charged per category on what is left after discounts, which
    /// are spread over the lines in proportion to their subtotal.
    private func tax(on lines: [BasketLine], after adjustments: [Adjustment]) -> Money {
        let subtotal = sum(lines.map(\.subtotal))
        guard subtotal.cents > 0 else {
            return .zero
        }
        let discount = sum(adjustments.map(\.amount))
        return sum(lines.map { line in
            let share = Double(line.subtotal.cents) / Double(subtotal.cents)
            let net = line.subtotal.cents - Int((Double(discount.cents) * share).rounded())
            return Money(cents: net).percent(line.product.category.taxRate)
        })
    }
}

// MARK: - Rule parsing

public enum RuleParseError: Error, Equatable {
    case unknownKind(String)
    case missingField(String)
}

/// `percent grocery 10`, `bogo ABC-123 2 1`, `threshold 50.00 5.00`.
public func parseRule(_ text: String) throws -> DiscountRule {
    let words = text.split(separator: " ").map(String.init)
    guard let kind = words.first else {
        throw RuleParseError.missingField("kind")
    }
    switch kind {
    case "percent":
        guard words.count == 3, let category = Category(rawValue: words[1]), let rate = Double(words[2]) else {
            throw RuleParseError.missingField("category or rate")
        }
        return PercentOffCategory(category: category, rate: rate)
    case "bogo":
        guard words.count == 4, let buy = Int(words[2]), let free = Int(words[3]) else {
            throw RuleParseError.missingField("buy or free")
        }
        return BuyXGetY(sku: normalizeSKU(words[1]), buy: buy, free: free)
    case "threshold":
        guard words.count == 3, let minimum = Money(parsing: words[1]), let off = Money(parsing: words[2]) else {
            throw RuleParseError.missingField("minimum or amount")
        }
        return ThresholdDiscount(minimum: minimum, off: off)
    default:
        throw RuleParseError.unknownKind(kind)
    }
}

public func parseRules(_ text: String) -> (rules: [DiscountRule], errors: [String]) {
    var rules: [DiscountRule] = []
    var errors: [String] = []
    for line in text.split(separator: "\n") where !line.hasPrefix("#") {
        do {
            rules.append(try parseRule(String(line)))
        } catch {
            errors.append("\(line): \(error)")
        }
    }
    return (rules, errors)
}

extension PricingEngine {
    /// One line per rule: whether it applies today and what it saves on the
    /// given basket.
    public func explain(_ lines: [BasketLine], on day: BusinessDay) -> [String] {
        rules.map { rule in
            guard rule.isActive(on: day) else {
                return "\(rule.label): not active"
            }
            let saved = rule.discount(for: lines)
            return saved.cents > 0 ? "\(rule.label): saves \(saved)" : "\(rule.label): no effect"
        }
    }

    public func bestRule(for lines: [BasketLine], on day: BusinessDay) -> DiscountRule? {
        activeRules(on: day).max { lhs, rhs in lhs.discount(for: lines) < rhs.discount(for: lines) }
    }
}
