package example.storefront

import example.storefront.data.Db
import example.storefront.service.Accounts
import example.storefront.service.Cart
import example.storefront.service.Catalog
import example.storefront.service.Checkout
import example.storefront.service.Inventory
import example.storefront.service.OrderMailer
import example.storefront.service.Orders
import example.storefront.service.PaymentGateway
import example.storefront.service.Pricing
import example.storefront.service.Returns
import example.storefront.service.Seed
import java.nio.file.Files
import java.nio.file.Path

/** Wires the business services over one database; tests build one per temporary directory. */
class Services(val dataDir: Path) {
    val db: Db = Db("jdbc:sqlite:${Files.createDirectories(dataDir).resolve("store.db")}")
    private val payments = PaymentGateway()
    val inventory = Inventory(db)
    val accounts = Accounts(db, payments)
    val catalog = Catalog(db)
    val cart = Cart(db, catalog)
    val pricing = Pricing(db)
    val orders = Orders(db, inventory)
    val checkout = Checkout(db, accounts, cart, pricing, inventory, payments, OrderMailer(dataDir), orders)
    val returns = Returns(db, orders, inventory)
    val seed = Seed(db, accounts, cart, checkout, orders, inventory)
}
