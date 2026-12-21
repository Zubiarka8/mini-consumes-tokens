package example.storefront.service

import example.storefront.data.Address
import example.storefront.data.Db
import example.storefront.data.Plan
import example.storefront.data.Roles
import example.storefront.data.StoreException
import example.storefront.data.User
import java.sql.ResultSet

private const val USER_SELECT = """SELECT u.Id, u.Email, u.Name, u.Role, p.Id AS PlanId, p.Code, p.Name AS PlanName, p.MonthlyFeeCents, p.DiscountPercent, p.FreeShipping
    FROM Users u LEFT JOIN Plans p ON p.Id = u.PlanId"""

fun ResultSet.toPlan(): Plan = Plan(getInt("PlanId"), getString("Code"), getString("PlanName"), getLong("MonthlyFeeCents"), getInt("DiscountPercent"), getInt("FreeShipping") == 1)

fun ResultSet.toUser(): User =
    User(getInt("Id"), getString("Email"), getString("Name"), getString("Role"), if (getObject("PlanId") == null) null else toPlan())

class Accounts(private val db: Db, private val payments: PaymentGateway) {
    fun find(id: Int): User? = db.one("$USER_SELECT WHERE u.Id = ?", id) { it.toUser() }

    fun findByEmail(email: String): User? = db.one("$USER_SELECT WHERE u.Email = ?", email.trim()) { it.toUser() }

    fun plans(): List<Plan> = db.read("SELECT Id AS PlanId, Code, Name AS PlanName, MonthlyFeeCents, DiscountPercent, FreeShipping FROM Plans ORDER BY MonthlyFeeCents") { it.toPlan() }

    fun register(name: String, email: String, password: String, role: String = Roles.CUSTOMER): User {
        Rules.required(name, "your name")?.let { throw StoreException(it, "name") }
        Rules.email(email)?.let { throw StoreException(it, "email") }
        Rules.password(password)?.let { throw StoreException(it, "password") }
        val id = db.tx {
            if (findByEmail(email) != null) throw StoreException("An account with that email already exists.", "email")
            db.insert("INSERT INTO Users (Email, Name, PasswordHash, Role) VALUES (?, ?, ?, ?)", email.trim(), name.trim(), Passwords.hash(password), role)
        }
        return find(id)!!
    }

    /** Null for an unknown email and for a wrong password alike, so callers cannot tell which one failed. */
    fun authenticate(email: String, password: String): User? {
        val stored = db.one("SELECT Id, PasswordHash FROM Users WHERE Email = ?", email.trim()) { it.getInt(1) to it.getString(2) } ?: return null
        return if (Passwords.verify(password, stored.second)) find(stored.first) else null
    }

    /** The seed command resets demo passwords and roles. */
    fun reset(userId: Int, role: String, password: String, planCode: String?) {
        db.update(
            "UPDATE Users SET Role = ?, PasswordHash = ?, PlanId = (SELECT Id FROM Plans WHERE Code = ?) WHERE Id = ?",
            role, Passwords.hash(password), planCode, userId,
        )
    }

    fun addresses(userId: Int): List<Address> =
        db.read("SELECT * FROM Addresses WHERE UserId = ? ORDER BY Id", userId) {
            Address(it.getInt("Id"), it.getInt("UserId"), it.getString("Line1"), it.getString("City"), it.getString("PostalCode"), it.getInt("IsDefault") == 1)
        }

    fun addAddress(userId: Int, line1: String, city: String, postalCode: String) {
        Rules.required(line1, "the street address")?.let { throw StoreException(it, "line1") }
        Rules.required(city, "the city")?.let { throw StoreException(it, "city") }
        Rules.required(postalCode, "the postal code")?.let { throw StoreException(it, "postalCode") }
        db.tx {
            val first = addresses(userId).isEmpty()
            db.insert("INSERT INTO Addresses (UserId, Line1, City, PostalCode, IsDefault) VALUES (?, ?, ?, ?, ?)", userId, line1.trim(), city.trim(), postalCode.trim(), first)
        }
    }

    /** Exactly one default per user: clear the others and set this one in one transaction. */
    fun setDefault(userId: Int, addressId: Int) = db.tx {
        if (addresses(userId).none { it.id == addressId }) throw StoreException("Choose one of your own addresses.", "addressId")
        db.update("UPDATE Addresses SET IsDefault = (Id = ?) WHERE UserId = ?", addressId, userId)
    }

    fun join(userId: Int, planCode: String, card: String) = db.tx {
        val plan = plans().firstOrNull { it.code == planCode } ?: throw StoreException("Choose one of the plans.", "plan")
        payments.charge(card, plan.monthlyFeeCents)
        db.update("UPDATE Users SET PlanId = ? WHERE Id = ?", plan.id, userId)
    }
}
