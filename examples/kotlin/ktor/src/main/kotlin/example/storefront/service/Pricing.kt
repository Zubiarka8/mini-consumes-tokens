package example.storefront.service

import example.storefront.data.CartLine
import example.storefront.data.Coupon
import example.storefront.data.CouponKind
import example.storefront.data.Db
import example.storefront.data.Money
import example.storefront.data.StoreException
import example.storefront.data.User
import example.storefront.data.instant
import java.sql.ResultSet
import java.time.Instant

data class Quote(val subtotalCents: Long, val memberDiscountCents: Long, val couponDiscountCents: Long, val shippingCents: Long, val coupon: Coupon?) {
    val discountCents: Long get() = memberDiscountCents + couponDiscountCents
    val totalCents: Long get() = subtotalCents - discountCents + shippingCents
    val subtotal: String get() = Money.format(subtotalCents)
    val discount: String get() = Money.format(discountCents)
    val shipping: String get() = Money.format(shippingCents)
    val total: String get() = Money.format(totalCents)
}

private fun ResultSet.toCoupon() = Coupon(
    getInt("Id"), getString("Code"), CouponKind.valueOf(getString("Kind")), getInt("Value"), getLong("MinSubtotalCents"), getInt("MembersOnly") == 1,
    instant("ValidFrom"), instant("ValidUntil"), getObject("MaxRedemptions")?.let { getInt("MaxRedemptions") }, getInt("Redemptions"),
)

class Pricing(private val db: Db) {
    fun quote(user: User?, lines: List<CartLine>, couponCode: String?): Quote {
        val subtotal = lines.sumOf { it.totalCents }
        val memberDiscount = user?.plan?.let { subtotal * it.discountPercent / 100 } ?: 0
        var coupon: Coupon? = null
        var couponDiscount = 0L
        if (!couponCode.isNullOrBlank()) {
            coupon = validateCoupon(user, couponCode.trim(), subtotal)
            val basis = subtotal - memberDiscount
            couponDiscount = if (coupon.kind == CouponKind.Percent) basis * coupon.value / 100 else minOf(basis, coupon.value * 100L)
        }
        val shipping = if (lines.isEmpty() || user?.plan?.freeShipping == true) 0 else SHIPPING_CENTS
        return Quote(subtotal, memberDiscount, couponDiscount, shipping, coupon)
    }

    /** Each rejection has its own message, reported against the coupon field. */
    fun validateCoupon(user: User?, code: String, subtotal: Long): Coupon {
        if (user == null) throw StoreException("Log in to use a coupon.", "couponCode")
        val coupon = db.one("SELECT * FROM Coupons WHERE Code = ?", code) { it.toCoupon() } ?: throw StoreException("That coupon code does not exist.", "couponCode")
        val now = Instant.now()
        if (now < coupon.validFrom) throw StoreException("That coupon is not active yet.", "couponCode")
        if (now > coupon.validUntil) throw StoreException("That coupon has expired.", "couponCode")
        if (coupon.membersOnly && !user.member) throw StoreException("That coupon is for members only.", "couponCode")
        if (subtotal < coupon.minSubtotalCents) throw StoreException("Spend at least ${Money.format(coupon.minSubtotalCents)} to use that coupon.", "couponCode")
        if (coupon.maxRedemptions != null && coupon.redemptions >= coupon.maxRedemptions) throw StoreException("That coupon has reached its usage limit.", "couponCode")
        if (db.one("SELECT 1 FROM CouponUses WHERE CouponId = ? AND UserId = ?", coupon.id, user.id) { 1 } != null) throw StoreException("You have already used that coupon.", "couponCode")
        return coupon
    }

    fun coupons(): List<Coupon> = db.read("SELECT * FROM Coupons ORDER BY Id") { it.toCoupon() }

    companion object {
        const val SHIPPING_CENTS = 500L
    }
}
