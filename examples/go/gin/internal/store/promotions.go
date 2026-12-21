package store

import (
	"strings"

	"ginstorefront/internal/models"
)

// CouponInput is the raw admin form; every field is trimmed and validated here, like the browser rules do.
type CouponInput struct {
	Code, Kind, Value, MinSubtotal, ValidUntil, Limit string
	MembersOnly                                       bool
}

// CreateCoupon validates every field and collects one message per field at fault; nothing is written on rejection.
func CreateCoupon(q Querier, in CouponInput) (map[string]string, error) {
	errs := map[string]string{}
	code := strings.TrimSpace(in.Code)
	if !IsCode(code) {
		errs["code"] = CodeMessage
	}
	if in.Kind != "percent" && in.Kind != "fixed" {
		errs["kind"] = "Choose percent or fixed."
	}
	max, msg := int64(100), "Enter a percentage from 1 to 100."
	if in.Kind == "fixed" {
		max, msg = 100000, "Enter whole currency units from 1 to 100000."
	}
	value, ok := ParseWhole(in.Value, 1, max)
	if !ok {
		errs["value"] = msg
	}
	var minimum int64
	if strings.TrimSpace(in.MinSubtotal) != "" {
		if minimum, ok = ParsePrice(in.MinSubtotal); !ok {
			errs["min_subtotal"] = PriceMessage
		}
	}
	until := strings.TrimSpace(in.ValidUntil)
	var round string
	if !DateShape(until) {
		errs["valid_until"] = DateMessage
	} else if err := q.QueryRow("SELECT COALESCE(date(?), '')", until).Scan(&round); err != nil || round != until {
		errs["valid_until"] = DateMessage
	}
	var limit any
	if strings.TrimSpace(in.Limit) != "" {
		n, ok := ParseWhole(in.Limit, 1, 999999)
		if !ok {
			errs["usage_limit"] = WholeMessage
		}
		limit = n
	}
	if len(errs) > 0 {
		return errs, Reject("Please fix the highlighted fields.")
	}
	var taken int
	if err := q.QueryRow("SELECT COUNT(*) FROM coupons WHERE code = ?", code).Scan(&taken); err != nil {
		return nil, internal(err)
	}
	if taken > 0 {
		return map[string]string{"code": "A coupon with that code already exists."}, Reject("Please fix the highlighted fields.")
	}
	_, err := q.Exec(`INSERT INTO coupons (code, kind, value, min_subtotal_cents, members_only, valid_from, valid_until, max_redemptions)
		VALUES (?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%SZ','now'), ?, ?)`, code, in.Kind, value, minimum, in.MembersOnly, until+"T23:59:59Z", limit)
	return nil, internal(err)
}

func Coupons(q Querier) ([]models.Coupon, error) {
	rows, err := q.Query("SELECT id, code, kind, value, min_subtotal_cents, members_only, valid_until, max_redemptions, redemptions FROM coupons ORDER BY id")
	if err != nil {
		return nil, internal(err)
	}
	defer rows.Close()
	var out []models.Coupon
	for rows.Next() {
		var c models.Coupon
		if err := rows.Scan(&c.ID, &c.Code, &c.Kind, &c.Value, &c.MinSubtotalCents, &c.MembersOnly, &c.ValidUntil, &c.MaxRedemptions, &c.Redemptions); err != nil {
			return nil, internal(err)
		}
		out = append(out, c)
	}
	return out, internal(rows.Err())
}

func Policies(q Querier) ([]models.Policy, error) {
	rows, err := q.Query("SELECT id, version, window_days, restocking_fee_percent, active, summary FROM return_policies ORDER BY version")
	if err != nil {
		return nil, internal(err)
	}
	defer rows.Close()
	var out []models.Policy
	for rows.Next() {
		var p models.Policy
		if err := rows.Scan(&p.ID, &p.Version, &p.WindowDays, &p.FeePercent, &p.Active, &p.Summary); err != nil {
			return nil, internal(err)
		}
		out = append(out, p)
	}
	return out, internal(rows.Err())
}

// CreatePolicy adds the next version and makes it the only active one; placed orders keep the version they stored.
func CreatePolicy(q Querier, days, fee, summary string) (map[string]string, error) {
	errs := map[string]string{}
	d, ok := ParseWhole(days, 1, 365)
	if !ok {
		errs["window_days"] = "Enter a number of days from 1 to 365."
	}
	f, ok := ParseWhole(fee, 0, 100)
	if !ok {
		errs["fee_percent"] = "Enter a percentage from 0 to 100."
	}
	if m := Required(summary, "a summary"); m != "" {
		errs["summary"] = m
	}
	if len(errs) > 0 {
		return errs, Reject("Please fix the highlighted fields.")
	}
	if _, err := q.Exec("UPDATE return_policies SET active = 0"); err != nil {
		return nil, internal(err)
	}
	_, err := q.Exec("INSERT INTO return_policies (version, window_days, restocking_fee_percent, active, summary) VALUES ((SELECT COALESCE(MAX(version), 0) + 1 FROM return_policies), ?, ?, 1, ?)", d, f, strings.TrimSpace(summary))
	return nil, internal(err)
}
