import Foundation

protocol Auditable {
    func audit(_ note: String)
}

final class Wallet: Auditable {
    var balance = 0

    func deposit(_ amount: Int) {
        balance += amount
        audit("deposit")
    }

    func audit(_ note: String) {
        print(note)
    }
}
