import Foundation

protocol Greeter {
    func greet() -> String
}

protocol UnusedProtocol {}

struct EnglishGreeter: Greeter {
    func greet() -> String { "hello" }
}

final class Registry {
    func register(_ name: String) {}
}

final class UnusedService {}

enum UnusedMode { case on, off }

typealias UnusedAlias = Int

typealias Name = String

func usedHelper(_ name: Name) -> String {
    sameFileHelper(name)
}

func sameFileHelper(_ name: String) -> String {
    name.uppercased()
}

func unusedHelper() {}
