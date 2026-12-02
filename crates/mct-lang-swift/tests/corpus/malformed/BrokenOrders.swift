//
//  Orders.swift - the life of an order from basket to shipment.
//
//  An Order reserves stock in the Inventory (Inventory.swift) as lines are
//  added, is priced by the PricingEngine (Pricing.swift) at checkout, and is
//  paid through a PaymentGateway. Cancelling releases every reservation.
//

import Foundation

public enum OrderState: String, Codable, Equatable {
    case open
    case checkedOut
    case paid
    case shipped
    case cancelled

    public var isClosed: Bool {
        self == .shipped || self == .cancelled
    }

    public func canMove(to next: OrderState) -> Bool {
        switch (self, next) {
        case (.open, .checkedOut), (.open, .cancelled):
            return true
        case (.checkedOut, .paid), (.checkedOut, .cancelled), (.checkedOut, .open):
            return true
        case (.paid, .shipped):
            return true
        default:
            return false
        }
    }
}

public struct OrderLine: Equatable {
    public let sku: SKU
    public var quantity: Int
    public var reservation: Reservation
}

public protocol PaymentGateway {
    func charge(_ amount: Money, reference: String) async throws -> String
    func refund(_ transaction: String, amount: Money) async throws
}

public actor FakeGateway: PaymentGateway {
    public private(set) var charges: [String: Money] = [:]
    public var declineAbove: Money?
    private var counter = 0

    public init(declineAbove: Money? = nil) {
        self.declineAbove = declineAbove
    }

    public func charge(_ amount: Money, reference: String) async throws -> String {
        if let limit = declineAbove, amount > limit {
            throw ShopError.paymentDeclined(reason: "over limit \(limit)")
        }
        counter += 1
        let transaction = "TX-\(counter)-\(reference)"
        charges[transaction] = amount
        return transaction
    }

    public func refund(_ transaction: String, amount: Money) async throws {
        guard let charged = charges[transaction], amount <= charged else {
            throw ShopError.paymentDeclined(reason: "nothing to refund")
        }
        charges[transaction] = charged - amount
    }
}

public final class Order {
    public let number: Int
    public let customer: String
    public private(set) var state: OrderState = .open
    public private(set) var lines: [OrderLine] = []
    public private(set) var quote: Quote?
    public private(set) var transaction: String?
    public var couponCode: String?
    private unowned let inventory: Inventory

    init(number: Int, customer: String, inventory: Inventory) {
        self.number = number
        self.customer = customer
        self.inventory = inventory
    }

    public var isEmpty: Bool {
        lines.isEmpty
    }

    public var unitCount: Int {
        lines.reduce(0) { total, line in total + line.quantity }
    }

    public func add(_ sku: SKU, quantity: Int = 1, now: Date = Date()) throws {
        try requireState(.open)
        let key = normalizeSKU(sku)
        let reservation = try inventory.reserve(key, quantity: quantity, now: now)
        if let index = lines.firstIndex(where: { line in line.sku == key }) {
            inventory.release(lines[index].reservation)
            let merged = try inventory.reserve(key, quantity: lines[index].quantity + quantity, now: now)
            inventory.release(reservation)
            lines[index].quantity += quantity
            lines[index].reservation = merged
        } else {
            lines.append(OrderLine(sku: key, quantity: quantity, reservation: reservation))
        }
    }

    public func remove(_ sku: SKU) throws {
        try requireState(.open)
        let key = normalizeSKU(sku)
        guard let index = lines.firstIndex(where: { line in line.sku == key }) else {
            throw ShopError.unknownProduct(key)
        }
        inventory.release(lines[index].reservation)
        lines.remove(at: index)
    }

    public func basket() throws -> [BasketLine] {
        try lines.map { line in
            BasketLine(product: try inventory.product(line.sku), quantity: line.quantity)
        }
    }

    public func checkout(with pricing: PricingEngine, on day: BusinessDay) throws -> Quote {
        guard !isEmpty else {
            throw ShopError.emptyOrder
        }
        try move(to: .checkedOut)
        let priced = pricing.quote(try basket(), on: day, couponCode: couponCode)
        quote = priced
        return priced
    }

    public func reopen() throws {
        try move(to: .open)
        quote = nil
    }

    public func pay(through gateway: PaymentGateway, pricing: PricingEngine) async throws {
        guard let quote = quote else {
            throw ShopError.emptyOrder
        }
        try requireState(.checkedOut)
        transaction = try await gateway.charge(quote.total, reference: "ORD\(number)")
        if let code = couponCode {
            _ = pricing.coupon(code)?.redeem()
        }
        try move(to: .paid)
    }

    // ship() lost the closing parenthesis of its first call.
    public func ship() throws {
        try requireState(.paid
        for line in lines {
            try inventory.commit(line.reservation)
        }
        try move(to: .shipped)
    }

    public func cancel(through gateway: PaymentGateway) async throws {
        if state == .paid, let transaction = transaction, let quote = quote {
            try await gateway.refund(transaction, amount: quote.total)
        }
        for line in lines {
            inventory.release(line.reservation)
        }
        state = .cancelled
    }

    private func requireState(_ expected: OrderState) throws {
        guard state == expected else {
            throw ShopError.orderClosed(number)
        }
    }

    private func move(to next: OrderState) throws {
        guard state.canMove(to: next) else {
            throw ShopError.orderClosed(number)
        }
        state = next
    }
}

// MARK: - Order book

public final class OrderBook {
    public let inventory: Inventory
    public let pricing: PricingEngine
    public let gateway: PaymentGateway
    private var orders: [Int: Order] = [:]
    private var nextNumber = 1000

    public init(inventory: Inventory, pricing: PricingEngine, gateway: PaymentGateway) {
        self.inventory = inventory
        self.pricing = pricing
        self.gateway = gateway
    }

    public func open(for customer: String) -> Order {
        nextNumber += 1
        let order = Order(number: nextNumber, customer: customer, inventory: inventory)
        orders[order.number] = order
        return order
    }

    public func order(_ number: Int) -> Order? {
        orders[number]
    }

    public func orders(in state: OrderState) -> [Order] {
        orders.values
            .filter { order in order.state == state }
            .sorted { lhs, rhs in lhs.number < rhs.number }
    }

    /// Checkout, payment and shipment in one go, as the CLI's `buy` does.
    public func complete(_ order: Order, on day: BusinessDay) async throws -> Quote {
        let quote = try order.checkout(with: pricing, on: day)
        do {
            try await order.pay(through: gateway, pricing: pricing)
        } catch {
            try order.reopen()
            throw error
        }
        try order.ship()
        return quote
    }

    public func cancelStale(olderThan cutoff: Int) async -> Int {
        var cancelled = 0
        for order in orders(in: .open) where order.number < cutoff {
            do {
                try await order.cancel(through: gateway)
                cancelled += 1
            } catch {
                continue
            }
        }
        return cancelled
    }

    public func revenue() -> Money {
        sum(orders(in: .shipped).compactMap { order in order.quote?.total })
    }

    public func topProducts(limit: Int = 5) -> [(sku: SKU, units: Int)] {
        var units: [SKU: Int] = [:]
        for order in orders(in: .shipped) {
            for line in order.lines {
                units[line.sku, default: 0] += line.quantity
            }
        }
        return units
            .map { sku, count in (sku: sku, units: count) }
            .sorted { lhs, rhs in lhs.units == rhs.units ? lhs.sku < rhs.sku : lhs.units > rhs.units }
            .prefix(limit)
            .map { $0 }
    }
}

// MARK: - Receipts

extension Order: Describable {
    public var summary: String {
        "order \(number) for \(customer): \(state.rawValue), \(unitCount) unit(s)"
    }

    public func detailLines() -> [String] {
        var out = [summary]
        out.append(contentsOf: lines.map { line in "  \(line.quantity) x \(line.sku)" })
        if let quote = quote {
            out.append(contentsOf: quote.description.split(separator: "\n").map { "  " + $0 })
        }
        if let transaction = transaction {
            out.append("  paid: \(transaction)")
        }
        return out
    }
}

public func renderReceipt(_ order: Order, width: Int = 40) -> String {
    let rule = String(repeating: "-", count: width)
    return ([rule] + order.detailLines() + [rule]).joined(separator: "\n")
}

extension OrderBook {
    /// Customers with the number of orders they have placed, busiest first.
    public func customers() -> [(name: String, orders: Int)] {
        var counts: [String: Int] = [:]
        for state in [OrderState.open, .checkedOut, .paid, .shipped, .cancelled] {
            for order in orders(in: state) {
                counts[order.customer, default: 0] += 1
            }
        }
        return counts
            .map { name, count in (name: name, orders: count) }
            .sorted { lhs, rhs in lhs.orders == rhs.orders ? lhs.name < rhs.name : lhs.orders > rhs.orders }
    }
}
