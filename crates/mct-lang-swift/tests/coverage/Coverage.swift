import Foundation
import os.log

// Globals: a constant and a variable at file scope.
let maxRetries = 3
var requestCount: Int = 0

// Functions with and without parameters, with and without a return type.
func ping() {
    requestCount += 1
}

func greet(name: String, times: Int) {
    for _ in 0..<times {
        print("hello \(name)")
    }
}

func now() -> Date {
    Date()
}

func clamp(_ value: Int, to limit: Int) -> Int {
    let bounded = min(value, limit)
    return bounded
}

// Classes, superclasses and methods.
class Animal {
    let name: String
    var legs: Int = 4

    init(name: String) {
        self.name = name
    }

    func speak() -> String {
        "..."
    }

    func describe() -> String {
        let sound = speak()
        return "\(name) says \(sound)"
    }
}

final class Dog: Animal, Hashable {
    static let species = "canis"

    override func speak() -> String {
        "woof"
    }

    func fetch(_ item: String) {
        ping()
        print(describe(), item)
    }

    deinit {}
}

// Language features: protocols, structs, enums with cases, extensions,
// actors, generics, typealiases, subscripts and async functions.
protocol Shape: CustomStringConvertible {
    var area: Double { get }
    func scaled(by factor: Double) -> Self
}

struct Circle: Shape {
    var radius: Double
    var area: Double { Double.pi * radius * radius }
    var description: String { "circle \(radius)" }

    func scaled(by factor: Double) -> Circle {
        Circle(radius: radius * factor)
    }

    subscript(index: Int) -> Double {
        radius * Double(index)
    }
}

enum Direction: String {
    case north
    case south
    typealias Raw = String
}

extension Circle {
    func perimeter() -> Double {
        2 * Double.pi * radius
    }
}

actor Counter {
    private var value = 0

    func increment() async -> Int {
        value += 1
        return value
    }
}

typealias Meters = Double

func largest<T: Comparable>(_ items: [T]) -> T? {
    items.max()
}
