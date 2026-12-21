package store

import (
	"database/sql"

	"ginstorefront/internal/models"
)

// PlaceOrder runs the purchase in the caller's transaction: lock order is product id, the card is charged last, and a
// decline returns an error so the caller rolls everything back. A repeated (customer, key) returns the first order.
// The bool is true when that earlier order was returned.
func PlaceOrder(q Querier, user *models.User, addressID int64, card, key, coupon string) (int64, bool, error) {
	var existing int64
	err := q.QueryRow("SELECT id FROM orders WHERE user_id = ? AND idempotency_key = ?", user.ID, key).Scan(&existing)
	if err == nil {
		return existing, true, nil
	}
	if !isNoRows(err) {
		return 0, false, internal(err)
	}
	if m := CardRule(card); m != "" {
		return 0, false, FieldError(m, "card")
	}
	var owner int64
	if err := q.QueryRow("SELECT user_id FROM addresses WHERE id = ?", addressID).Scan(&owner); err != nil || owner != user.ID {
		return 0, false, FieldError("Choose one of your delivery addresses.", "address")
	}
	lines, err := CartLines(q, UserOwner(user.ID))
	if err != nil {
		return 0, false, err
	}
	if len(lines) == 0 {
		return 0, false, Reject("Your cart is empty.")
	}
	for _, l := range lines {
		p, err := ProductByID(q, l.ProductID)
		if err != nil {
			return 0, false, err
		}
		if p.MembersOnly && !user.IsMember() {
			return 0, false, Reject(p.Name + " is for members only.")
		}
		if err := Adjust(q, l.ProductID, -l.Quantity, "sale", "checkout"); err != nil {
			return 0, false, Reject("Not enough stock for " + l.Name + ".")
		}
	}
	quote, err := MakeQuote(q, user, lines, coupon)
	if err != nil {
		return 0, false, err
	}
	var version int64
	if err := q.QueryRow("SELECT version FROM return_policies WHERE active = 1").Scan(&version); err != nil {
		return 0, false, internal(err)
	}
	res, err := q.Exec(`INSERT INTO orders (user_id, idempotency_key, status, subtotal_cents, discount_cents, shipping_cents, total_cents, policy_version)
		VALUES (?, ?, ?, ?, ?, ?, ?, ?)`, user.ID, key, models.StatusPending, quote.Subtotal, quote.Discount(), quote.Shipping, quote.Total(), version)
	if err != nil {
		return 0, false, internal(err)
	}
	id, _ := res.LastInsertId()
	for _, l := range lines {
		if _, err := q.Exec("INSERT INTO order_lines (order_id, product_id, product_name, unit_price_cents, quantity) VALUES (?, ?, ?, ?, ?)", id, l.ProductID, l.Name, l.UnitPrice, l.Quantity); err != nil {
			return 0, false, internal(err)
		}
	}
	if quote.CouponID != 0 {
		if _, err := q.Exec("INSERT INTO coupon_uses (coupon_id, user_id) VALUES (?, ?)", quote.CouponID, user.ID); err != nil {
			return 0, false, internal(err)
		}
		if _, err := q.Exec("UPDATE coupons SET redemptions = redemptions + 1 WHERE id = ?", quote.CouponID); err != nil {
			return 0, false, internal(err)
		}
	}
	if err := recordEvent(q, id, models.StatusPending, "Order placed"); err != nil {
		return 0, false, err
	}
	if err := ClearCart(q, UserOwner(user.ID)); err != nil {
		return 0, false, err
	}
	if err := enqueueConfirmation(q, id, user.Email); err != nil {
		return 0, false, err
	}
	if err := Charge(card); err != nil {
		return 0, false, err
	}
	return id, false, nil
}

// Checkout places the order in one transaction, then delivers the confirmation. The returned bool is true when the
// confirmation could not be written: the order is still placed and paid.
func (d *DB) Checkout(user *models.User, addressID int64, card, key, coupon string) (orderID int64, mailFailed bool, err error) {
	err = d.Tx(func(tx *sql.Tx) error {
		var e error
		orderID, _, e = PlaceOrder(tx, user, addressID, card, key, coupon)
		return e
	})
	if err != nil {
		return 0, false, err
	}
	// Runs for a retry too: an earlier delivery may have failed.
	return orderID, d.DeliverConfirmation(orderID) != nil, nil
}
