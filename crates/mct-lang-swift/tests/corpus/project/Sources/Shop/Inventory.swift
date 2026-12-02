//
//  Inventory.swift - stock levels, reservations and restocking.
//
//  The inventory owns every Product (Models.swift) and how many units are
//  on the shelf. An order reserves units before it is paid; a reservation
//  that is neither committed nor released expires and returns its units.
//

import Foundation

public struct StockLevel: Equatable {
    public var onHand: Int
    public var reserved: Int
    public var reorderPoint: Int
    public var reorderQuantity: Int

    public init(onHand: Int, reorderPoint: Int = 5, reorderQuantity: Int = 20) {
        self.onHand = onHand
        self.reserved = 0
        self.reorderPoint = reorderPoint
        self.reorderQuantity = reorderQuantity
    }

    public var available: Int {
        max(0, onHand - reserved)
    }

    public var needsReorder: Bool {
        available <= reorderPoint
    }
}

public struct Reservation: Identified, Hashable {
    public let id: UUID
    public let sku: SKU
    public let quantity: Int
    public let expiresAt: Date

    public func isExpired(at now: Date) -> Bool {
        now >= expiresAt
    }
}

public protocol InventoryObserver: AnyObject {
    func inventory(_ inventory: Inventory, didRunLowOn sku: SKU, available: Int)
    func inventory(_ inventory: Inventory, didRestock sku: SKU, quantity: Int)
}

public enum StockMovement: Equatable {
    case received(SKU, Int)
    case reserved(SKU, Int)
    case released(SKU, Int)
    case shipped(SKU, Int)
    case adjusted(SKU, Int, reason: String)

    public var sku: SKU {
        switch self {
        case let .received(sku, _), let .reserved(sku, _), let .released(sku, _), let .shipped(sku, _):
            return sku
        case let .adjusted(sku, _, _):
            return sku
        }
    }
}

public final class Inventory {
    public static let reservationLifetime: TimeInterval = 15 * 60

    private(set) var products: [SKU: Product] = [:]
    private(set) var levels: [SKU: StockLevel] = [:]
    private(set) var reservations: [UUID: Reservation] = [:]
    private(set) var movements: [StockMovement] = []
    public weak var observer: InventoryObserver?

    public init() {}

    // MARK: Products

    @discardableResult
    public func register(_ product: Product, onHand: Int = 0) throws -> Product {
        guard isValidSKU(product.sku) else {
            throw ShopError.invalidSKU(product.sku)
        }
        products[product.sku] = product
        if levels[product.sku] == nil {
            levels[product.sku] = StockLevel(onHand: onHand)
        }
        record(.received(product.sku, onHand))
        return product
    }

    public func product(_ sku: SKU) throws -> Product {
        guard let product = products[normalizeSKU(sku)] else {
            throw ShopError.unknownProduct(sku)
        }
        return product
    }

    public func level(_ sku: SKU) -> StockLevel? {
        levels[normalizeSKU(sku)]
    }

    public func search(_ query: String, in category: Category? = nil) -> [Product] {
        products.values
            .filter { product in category == nil || product.category == category }
            .filter { product in product.matches(query) }
            .sorted { lhs, rhs in lhs.name < rhs.name }
    }

    // MARK: Reservations

    public func reserve(_ sku: SKU, quantity: Int, now: Date = Date()) throws -> Reservation {
        let product = try self.product(sku)
        expireReservations(now: now)
        guard var level = levels[product.sku], level.available >= quantity else {
            let available = levels[product.sku]?.available ?? 0
            throw ShopError.insufficientStock(product.sku, requested: quantity, available: available)
        }
        level.reserved += quantity
        levels[product.sku] = level
        let reservation = Reservation(
            id: UUID(),
            sku: product.sku,
            quantity: quantity,
            expiresAt: now.addingTimeInterval(Inventory.reservationLifetime)
        )
        reservations[reservation.id] = reservation
        record(.reserved(product.sku, quantity))
        notifyIfLow(product.sku)
        return reservation
    }

    public func release(_ reservation: Reservation) {
        guard reservations.removeValue(forKey: reservation.id) != nil else {
            return
        }
        levels[reservation.sku]?.reserved -= reservation.quantity
        record(.released(reservation.sku, reservation.quantity))
    }

    public func commit(_ reservation: Reservation) throws {
        guard reservations.removeValue(forKey: reservation.id) != nil else {
            throw ShopError.insufficientStock(reservation.sku, requested: reservation.quantity, available: 0)
        }
        levels[reservation.sku]?.reserved -= reservation.quantity
        levels[reservation.sku]?.onHand -= reservation.quantity
        record(.shipped(reservation.sku, reservation.quantity))
        notifyIfLow(reservation.sku)
    }

    @discardableResult
    public func expireReservations(now: Date) -> Int {
        let expired = reservations.values.filter { reservation in reservation.isExpired(at: now) }
        for reservation in expired {
            release(reservation)
        }
        return expired.count
    }

    // MARK: Stock changes

    public func receive(_ sku: SKU, quantity: Int) throws {
        let product = try self.product(sku)
        levels[product.sku, default: StockLevel(onHand: 0)].onHand += quantity
        record(.received(product.sku, quantity))
        observer?.inventory(self, didRestock: product.sku, quantity: quantity)
    }

    public func adjust(_ sku: SKU, by delta: Int, reason: String) throws {
        let product = try self.product(sku)
        let current = levels[product.sku]?.onHand ?? 0
        levels[product.sku, default: StockLevel(onHand: 0)].onHand = max(0, current + delta)
        record(.adjusted(product.sku, delta, reason: reason))
        notifyIfLow(product.sku)
    }

    public func restockPlan() -> [(sku: SKU, quantity: Int)] {
        levels
            .filter { _, level in level.needsReorder }
            .map { sku, level in (sku: sku, quantity: level.reorderQuantity) }
            .sorted { lhs, rhs in lhs.sku < rhs.sku }
    }

    public func applyRestockPlan() throws -> Int {
        var units = 0
        for line in restockPlan() {
            try receive(line.sku, quantity: line.quantity)
            units += line.quantity
        }
        return units
    }

    // MARK: Reporting

    public func stockValue() -> Money {
        sum(levels.compactMap { sku, level in
            products[sku].map { product in product.listPrice.times(level.onHand) }
        })
    }

    public func movements(for sku: SKU) -> [StockMovement] {
        let key = normalizeSKU(sku)
        return movements.filter { movement in movement.sku == key }
    }

    public func lowStockReport() -> [String] {
        restockPlan().map { line in
            let name = products[line.sku]?.name ?? line.sku
            let available = levels[line.sku]?.available ?? 0
            return "\(line.sku)\t\(name)\t\(available) left, reorder \(line.quantity)"
        }
    }

    private func record(_ movement: StockMovement) {
        movements.append(movement)
        if movements.count > 10_000 {
            movements.removeFirst(movements.count - 10_000)
        }
    }

    private func notifyIfLow(_ sku: SKU) {
        guard let level = levels[sku], level.needsReorder else {
            return
        }
        observer?.inventory(self, didRunLowOn: sku, available: level.available)
    }
}

// MARK: - Import

extension Inventory {
    /// One product per line: `SKU;name;category;price;on hand`.
    public func importCSV(_ text: String) -> (imported: Int, errors: [String]) {
        var imported = 0
        var errors: [String] = []
        for (index, line) in text.split(separator: "\n").enumerated() {
            let fields = line.split(separator: ";", omittingEmptySubsequences: false).map(String.init)
            if line.hasPrefix("#") || line.trimmingCharacters(in: .whitespaces).isEmpty {
                continue
            }
            guard fields.count == 5 else {
                errors.append("line \(index + 1): expected 5 fields, got \(fields.count)")
                continue
            }
            guard let category = Category(rawValue: fields[2].lowercased()) else {
                errors.append("line \(index + 1): unknown category \(fields[2])")
                continue
            }
            guard let price = Money(parsing: fields[3]), let onHand = Int(fields[4]) else {
                errors.append("line \(index + 1): bad price or quantity")
                continue
            }
            let product = Product(sku: fields[0], name: fields[1], category: category, listPrice: price)
            do {
                try register(product, onHand: onHand)
                imported += 1
            } catch {
                errors.append("line \(index + 1): \(error)")
            }
        }
        return (imported, errors)
    }

    public func exportCSV() -> String {
        var lines = ["# sku;name;category;price;on hand"]
        for product in products.values.sorted(by: { lhs, rhs in lhs.sku < rhs.sku }) {
            let onHand = levels[product.sku]?.onHand ?? 0
            let price = String(format: "%.2f", Double(product.listPrice.cents) / 100.0)
            lines.append("\(product.sku);\(product.name);\(product.category.rawValue);\(price);\(onHand)")
        }
        return lines.joined(separator: "\n")
    }
}

// MARK: - Logging observer

public final class LowStockLog: InventoryObserver {
    public private(set) var entries: [String] = []

    public init() {}

    public func inventory(_ inventory: Inventory, didRunLowOn sku: SKU, available: Int) {
        entries.append("low: \(sku) (\(available))")
    }

    public func inventory(_ inventory: Inventory, didRestock sku: SKU, quantity: Int) {
        entries.append("restock: \(sku) +\(quantity)")
    }

    public func drain() -> [String] {
        defer { entries.removeAll() }
        return entries
    }
}

extension Inventory {
    public func availability(of skus: [SKU]) -> [SKU: Int] {
        var result: [SKU: Int] = [:]
        for sku in skus {
            result[normalizeSKU(sku)] = level(sku)?.available ?? 0
        }
        return result
    }

    public func categories() -> [Category: Int] {
        Dictionary(grouping: products.values, by: \.category).mapValues(\.count)
    }
}
