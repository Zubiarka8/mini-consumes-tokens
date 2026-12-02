//
//  main.swift - the `shop` command line front end.
//
//  Loads the inventory (Inventory.swift) and pricing rules (Pricing.swift)
//  from files, opens an OrderBook (Orders.swift) against a fake payment
//  gateway and runs one command:
//
//      shop [--stock stock.csv] [--rules rules.txt] [--day YYYY-MM-DD] <command> [args...]
//

import Foundation
import Shop

let version = "2.1.0"

enum ExitCode: Int32 {
    case ok = 0
    case usage = 64
    case data = 65
    case io = 74
}

struct Options {
    var stockPath = "stock.csv"
    var rulesPath: String?
    var day = BusinessDay(date: Date())
    var command = ""
    var arguments: [String] = []
}

struct UsageError: Error, CustomStringConvertible {
    let description: String
}

func parseOptions(_ argv: [String]) throws -> Options {
    var options = Options()
    var rest = argv.dropFirst()
    while let flag = rest.first, flag.hasPrefix("--") {
        rest = rest.dropFirst()
        guard let value = rest.first else {
            throw UsageError(description: "\(flag) needs a value")
        }
        rest = rest.dropFirst()
        switch flag {
        case "--stock":
            options.stockPath = value
        case "--rules":
            options.rulesPath = value
        case "--day":
            guard let day = parseBusinessDay(value) else {
                throw UsageError(description: "bad day \(value)")
            }
            options.day = day
        default:
            throw UsageError(description: "unknown option \(flag)")
        }
    }
    guard let command = rest.first else {
        throw UsageError(description: "missing command")
    }
    options.command = command
    options.arguments = Array(rest.dropFirst())
    return options
}

func readFile(_ path: String) throws -> String {
    try String(contentsOfFile: path, encoding: .utf8)
}

func warn(_ message: String) {
    FileHandle.standardError.write(Data("shop: \(message)\n".utf8))
}

// MARK: - Application

final class ShopApp {
    let inventory = Inventory()
    let pricing = PricingEngine()
    let gateway = FakeGateway(declineAbove: Money(cents: 500_000))
    let lowStock = LowStockLog()
    let options: Options
    lazy var book = OrderBook(inventory: inventory, pricing: pricing, gateway: gateway)

    init(options: Options) {
        self.options = options
        inventory.observer = lowStock
    }

    func load() throws {
        let (imported, errors) = inventory.importCSV(try readFile(options.stockPath))
        errors.forEach(warn)
        if imported == 0 {
            throw UsageError(description: "no products in \(options.stockPath)")
        }
        if let path = options.rulesPath {
            let (rules, ruleErrors) = parseRules(try readFile(path))
            ruleErrors.forEach(warn)
            rules.forEach(pricing.add)
        }
        pricing.addCoupon(Coupon(code: "welcome", rule: ThresholdDiscount(minimum: Money(cents: 2000), off: Money(cents: 500))))
    }

    func run() async -> ExitCode {
        do {
            try load()
            return try await dispatch(options.command, options.arguments)
        } catch let error as ShopError {
            warn(error.description)
            return ExitCode(rawValue: error.exitCode) ?? .data
        } catch let error as UsageError {
            warn(error.description)
            printUsage()
            return .usage
        } catch {
            warn("\(error)")
            return .io
        }
    }

    func dispatch(_ command: String, _ args: [String]) async throws -> ExitCode {
        switch command {
        case "search":
            return search(args.joined(separator: " "))
        case "show":
            return try show(try argument(args, 0, "sku"))
        case "quote":
            return try quote(args)
        case "buy":
            return try await buy(customer: try argument(args, 0, "customer"), items: Array(args.dropFirst()))
        case "restock":
            return try restock()
        case "low":
            inventory.lowStockReport().forEach { print($0) }
            return .ok
        case "rules":
            return explainRules(args)
        case "report":
            return report()
        case "customers":
            return listCustomers()
        case "stale":
            return await cancelStale(try argument(args, 0, "order number"))
        case "export":
            print(inventory.exportCSV())
            return .ok
        case "version":
            print("shop \(version)")
            return .ok
        default:
            throw UsageError(description: "unknown command \(command)")
        }
    }

    // MARK: Commands

    func search(_ query: String) -> ExitCode {
        let products = inventory.search(query)
        for product in products {
            let available = inventory.level(product.sku)?.available ?? 0
            print("\(product.summary)  [\(available) in stock]")
        }
        print("\(products.count) result(s)")
        return .ok
    }

    func show(_ sku: String) throws -> ExitCode {
        let product = try inventory.product(sku)
        product.detailLines().forEach { print($0) }
        for movement in inventory.movements(for: sku).suffix(5) {
            print("  \(movement)")
        }
        return .ok
    }

    func quote(_ args: [String]) throws -> ExitCode {
        let lines = try parseItems(args)
        let priced = pricing.quote(lines, on: options.day)
        print(priced.description)
        return .ok
    }

    func buy(customer: String, items: [String]) async throws -> ExitCode {
        let order = book.open(for: customer)
        for (sku, quantity) in try parseItemPairs(items) {
            try order.add(sku, quantity: quantity)
        }
        order.couponCode = items.first { $0.hasPrefix("coupon=") }.map { String($0.dropFirst(7)) }
        _ = try await book.complete(order, on: options.day)
        print(renderReceipt(order))
        lowStock.drain().forEach { print($0) }
        return .ok
    }

    func restock() throws -> ExitCode {
        let units = try inventory.applyRestockPlan()
        print("received \(units) unit(s)")
        lowStock.drain().forEach { print($0) }
        return .ok
    }

    func explainRules(_ args: [String]) -> ExitCode {
        let lines = (try? parseItems(args)) ?? []
        pricing.explain(lines, on: options.day).forEach { print($0) }
        if let best = pricing.bestRule(for: lines, on: options.day) {
            print("best: \(best.label)")
        }
        return .ok
    }

    func report() -> ExitCode {
        print("stock value: \(inventory.stockValue())")
        print("revenue: \(book.revenue())")
        for (sku, units) in book.topProducts() {
            let name = (try? inventory.product(sku).name) ?? sku
            print("  \(units)\t\(sku)\t\(name)")
        }
        for customer in book.customers() {
            print("  \(customer.orders) order(s)\t\(customer.name)")
        }
        for (category, count) in inventory.categories().sorted(by: { $0.key.rawValue < $1.key.rawValue }) {
            print("  \(category.label): \(count) product(s)")
        }
        return .ok
    }

    func listCustomers() -> ExitCode {
        let customers = book.customers()
        customers.forEach { print("\($0.orders)\t\($0.name)") }
        print("\(customers.count) customer(s)")
        return .ok
    }

    func cancelStale(_ cutoff: String) async -> ExitCode {
        guard let number = Int(cutoff) else {
            warn("bad order number \(cutoff)")
            return .usage
        }
        let cancelled = await book.cancelStale(olderThan: number)
        print("cancelled \(cancelled) open order(s)")
        return .ok
    }

    // MARK: Arguments

    func argument(_ args: [String], _ index: Int, _ name: String) throws -> String {
        guard index < args.count else {
            throw UsageError(description: "missing \(name)")
        }
        return args[index]
    }

    /// `ABC-123x2 DEF-456` → [("ABC-123", 2), ("DEF-456", 1)]; `key=value`
    /// words are options, not items.
    func parseItemPairs(_ words: [String]) throws -> [(SKU, Int)] {
        try words.filter { !$0.contains("=") }.map { word in
            let parts = word.split(separator: "x", maxSplits: 1)
            let sku = normalizeSKU(String(parts[0]))
            guard isValidSKU(sku) else {
                throw ShopError.invalidSKU(word)
            }
            let quantity = parts.count == 2 ? Int(parts[1]) ?? 1 : 1
            return (sku, max(1, quantity))
        }
    }

    func parseItems(_ words: [String]) throws -> [BasketLine] {
        try parseItemPairs(words).map { sku, quantity in
            BasketLine(product: try inventory.product(sku), quantity: quantity)
        }
    }
}

func printUsage() {
    let commands = [
        "search <words...>",
        "show <sku>",
        "quote <sku>[x<n>]...",
        "buy <customer> <sku>[x<n>]... [coupon=<code>]",
        "restock",
        "low",
        "report",
        "customers",
        "stale <order number>",
        "rules [<sku>[x<n>]...]",
        "export",
        "version",
    ]
    warn("usage: shop [--stock file] [--rules file] [--day YYYY-MM-DD] <command>")
    commands.forEach { warn("  " + $0) }
}

// MARK: - Entry point

let exitCode: ExitCode
do {
    let options = try parseOptions(CommandLine.arguments)
    exitCode = await ShopApp(options: options).run()
} catch {
    warn("\(error)")
    printUsage()
    exitCode = .usage
}
exit(exitCode.rawValue)
