package store

import (
	"fmt"

	"ginstorefront/internal/models"
)

const ShippingCents models.Money = 500

type Quote struct {
	Subtotal, MemberDiscount, CouponDiscount, Shipping models.Money
	CouponID                                           int64
}

func (q Quote) Discount() models.Money { return q.MemberDiscount + q.CouponDiscount }
func (q Quote) Total() models.Money    { return q.Subtotal - q.Discount() + q.Shipping }

// MakeQuote prices the lines for the user; a non-blank coupon code is validated and its rejection names the coupon field.
func MakeQuote(q Querier, user *models.User, lines []models.CartLine, code string) (Quote, error) {
	var quote Quote
	for _, l := range lines {
		quote.Subtotal += l.Total
	}
	if user.IsMember() {
		quote.MemberDiscount = quote.Subtotal * models.Money(user.Plan.DiscountPercent) / 100
	}
	if trimmed := trim(code); trimmed != "" {
		c, err := validateCoupon(q, user, trimmed, quote.Subtotal)
		if err != nil {
			return quote, err
		}
		basis := quote.Subtotal - quote.MemberDiscount
		if c.Kind == "percent" {
			quote.CouponDiscount = basis * models.Money(c.Value) / 100
		} else {
			quote.CouponDiscount = min(basis, models.Money(c.Value*100))
		}
		quote.CouponID = c.ID
	}
	if len(lines) > 0 && !(user.IsMember() && user.Plan.FreeShipping) {
		quote.Shipping = ShippingCents
	}
	return quote, nil
}

// validateCoupon gives each rejection its own message, reported against the coupon field.
func validateCoupon(q Querier, user *models.User, code string, subtotal models.Money) (*models.Coupon, error) {
	reject := func(msg string) error { return FieldError(msg, "coupon") }
	if user == nil {
		return nil, reject("Log in to use a coupon.")
	}
	var c models.Coupon
	var max *int64
	err := q.QueryRow(`SELECT id, kind, value, min_subtotal_cents, members_only, valid_from, valid_until, max_redemptions, redemptions
		FROM coupons WHERE code = ?`, code).Scan(&c.ID, &c.Kind, &c.Value, &c.MinSubtotalCents, &c.MembersOnly, &c.ValidFrom, &c.ValidUntil, &max, &c.Redemptions)
	if isNoRows(err) {
		return nil, reject("That coupon code does not exist.")
	}
	if err != nil {
		return nil, internal(err)
	}
	c.MaxRedemptions = max
	var now string
	if err := q.QueryRow("SELECT strftime('%Y-%m-%dT%H:%M:%SZ','now')").Scan(&now); err != nil {
		return nil, internal(err)
	}
	switch {
	case now < c.ValidFrom:
		return nil, reject("That coupon is not active yet.")
	case now > c.ValidUntil:
		return nil, reject("That coupon has expired.")
	case c.MembersOnly && !user.IsMember():
		return nil, reject("That coupon is for members only.")
	case int64(subtotal) < c.MinSubtotalCents:
		return nil, reject(fmt.Sprintf("Spend at least %s to use that coupon.", models.Money(c.MinSubtotalCents)))
	case max != nil && c.Redemptions >= *max:
		return nil, reject("That coupon has reached its usage limit.")
	}
	var used int
	if err := q.QueryRow("SELECT COUNT(*) FROM coupon_uses WHERE coupon_id = ? AND user_id = ?", c.ID, user.ID).Scan(&used); err != nil {
		return nil, internal(err)
	}
	if used > 0 {
		return nil, reject("You have already used that coupon.")
	}
	return &c, nil
}
