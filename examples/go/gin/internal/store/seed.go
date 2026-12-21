package store

import (
	"database/sql"
	"fmt"
	"strings"

	"ginstorefront/internal/models"
)

type seedItem struct {
	name       string
	price      int64
	stock      int64
	membersOnl bool
}

type seedCategory struct {
	name  string
	items []seedItem
}

var seedCatalog = []seedCategory{
	{"Kitchen", []seedItem{{"Enamel Mug", 1200, 30, false}, {"Pour-over Kettle", 4850, 8, false}, {"Walnut Cutting Board", 3900, 5, false}, {"Copper Saucepan", 12900, 3, true}}},
	{"Outdoors", []seedItem{{"Trail Water Bottle", 1600, 25, false}, {"Wool Beanie", 2200, 18, false}, {"Compact Tent", 18900, 2, false}, {"Field Binoculars", 9500, 4, false}}},
	{"Stationery", []seedItem{{"Dot Grid Notebook", 550, 40, false}, {"Fountain Pen", 2800, 12, false}, {"Brass Pencil Case", 1990, 0, false}, {"Archival Ink Set", 3400, 6, true}}},
}

// Alt text per bundled photo in gallery order; credits are in static/img/photos/CREDITS.md.
var seedPhotos = map[string][]string{
	"dot-grid-notebook":    {"Close-up of a spiral notebook binding", "Hand writing in an open notebook"},
	"fountain-pen":         {"Close-up of a two-tone fountain pen nib", "Fountain pen writing on paper"},
	"brass-pencil-case":    {"Assorted school pencil cases", "Pencil case filled with pencils"},
	"archival-ink-set":     {"Old glass inkwell", "Decorative metal inkwell"},
	"enamel-mug":           {"White enamel mug", "Enamel mug on a table"},
	"pour-over-kettle":     {"Cast iron tea kettle", "Pour-over coffee setup with a kettle"},
	"walnut-cutting-board": {"Wooden cutting board", "Chopping onions on a wooden cutting board"},
	"trail-water-bottle":   {"Several reusable water bottles"},
	"wool-beanie":          {"Knit cap with a matching loop scarf", "Knit cap with a neck warmer"},
	"compact-tent":         {"Dome tent at a lakeside campsite", "Tent pitched beside a mountain trail"},
	"field-binoculars":     {"Pair of binoculars", "Compact 8x30 binoculars"},
}

// Seed loads deterministic fictional data and resets the demo passwords. It returns the password in use: a given one
// must follow the demo policy, otherwise an all-digit one is generated.
func (d *DB) Seed(password string) (string, error) {
	if password == "" {
		password = digitsOnly(randomHex(6))
	}
	if !IsValidPassword(password) {
		return "", FieldError(PasswordRule, "password")
	}
	err := d.Tx(func(tx *sql.Tx) error {
		if err := seedCatalogRows(tx); err != nil {
			return err
		}
		if err := seedPromotions(tx); err != nil {
			return err
		}
		for _, u := range []struct{ role, email, name, plan string }{
			{models.RoleManager, "maria.manager@storefront.example", "Maria", ""},
			{models.RoleSupport, "sam.support@storefront.example", "Sam", ""},
			{models.RoleCustomer, "alice@storefront.example", "Alice", ""},
			{models.RoleCustomer, "bruno@storefront.example", "Bruno", "plus"},
		} {
			user, err := FindByEmail(tx, u.email)
			if err != nil {
				return err
			}
			if user == nil {
				if user, err = Register(tx, u.name, u.email, password, u.role); err != nil {
					return err
				}
			}
			if err := ResetUser(tx, user.ID, u.role, password, u.plan); err != nil {
				return err
			}
			if addrs, err := Addresses(tx, user.ID); err != nil {
				return err
			} else if len(addrs) == 0 {
				if err := AddAddress(tx, user.ID, "12 Harbour Street", "Portville", "40100"); err != nil {
					return err
				}
			}
		}
		return nil
	})
	if err != nil {
		return "", err
	}
	return password, d.Tx(sampleOrder)
}

func digitsOnly(hexText string) string {
	out := make([]byte, len(hexText))
	for i := range hexText {
		out[i] = '0' + hexText[i]%10
	}
	return string(out)
}

func seedCatalogRows(tx *sql.Tx) error {
	for _, c := range seedCatalog {
		cslug := Slug(c.name)
		if _, err := tx.Exec("INSERT INTO categories (name, slug) VALUES (?, ?) ON CONFLICT (slug) DO UPDATE SET name = excluded.name", c.name, cslug); err != nil {
			return err
		}
		var cid int64
		if err := tx.QueryRow("SELECT id FROM categories WHERE slug = ?", cslug).Scan(&cid); err != nil {
			return err
		}
		for _, it := range c.items {
			pslug := Slug(it.name)
			var seen int
			_ = tx.QueryRow("SELECT COUNT(*) FROM products WHERE slug = ?", pslug).Scan(&seen)
			_, err := tx.Exec(`INSERT INTO products (category_id, name, slug, description, short_description, price_cents, stock, members_only) VALUES (?, ?, ?, ?, ?, ?, 0, ?)
				ON CONFLICT (slug) DO UPDATE SET category_id = excluded.category_id, name = excluded.name, description = excluded.description,
				short_description = excluded.short_description, price_cents = excluded.price_cents, members_only = excluded.members_only`,
				cid, it.name, pslug, fmt.Sprintf("%s, part of our %s range.", it.name, strings.ToLower(c.name)), fmt.Sprintf("%s from the %s range.", it.name, strings.ToLower(c.name)), it.price, it.membersOnl)
			if err != nil {
				return err
			}
			var id int64
			if err := tx.QueryRow("SELECT id FROM products WHERE slug = ?", pslug).Scan(&id); err != nil {
				return err
			}
			if _, err := tx.Exec("DELETE FROM product_images WHERE product_id = ?", id); err != nil {
				return err
			}
			for i, alt := range seedPhotos[pslug] {
				if _, err := tx.Exec("INSERT INTO product_images (product_id, position, path, alt_text) VALUES (?, ?, ?, ?)", id, i, fmt.Sprintf("/img/photos/%s-%d.jpg", pslug, i+1), alt); err != nil {
					return err
				}
			}
			if seen == 0 && it.stock > 0 {
				if err := Adjust(tx, id, it.stock, "restock", "seed"); err != nil {
					return err
				}
			}
		}
	}
	return nil
}

func seedPromotions(tx *sql.Tx) error {
	for _, p := range []struct {
		code, name string
		fee, pct   int
		free       bool
	}{{"basic", "Basic", 399, 5, false}, {"plus", "Plus", 799, 10, true}} {
		if _, err := tx.Exec(`INSERT INTO plans (code, name, monthly_fee_cents, discount_percent, free_shipping) VALUES (?, ?, ?, ?, ?)
			ON CONFLICT (code) DO UPDATE SET name = excluded.name, monthly_fee_cents = excluded.monthly_fee_cents, discount_percent = excluded.discount_percent, free_shipping = excluded.free_shipping`, p.code, p.name, p.fee, p.pct, p.free); err != nil {
			return err
		}
	}
	// Value is a percent for percent coupons and whole currency units for fixed ones.
	for _, c := range []struct {
		code, kind string
		value, min int
		members    bool
		until      string
		limit      any
	}{
		{"WELCOME10", "percent", 10, 0, false, "2030-01-01T00:00:00Z", nil},
		{"PLUS15", "percent", 15, 0, true, "2030-01-01T00:00:00Z", nil},
		{"BIG20", "fixed", 20, 10000, false, "2030-01-01T00:00:00Z", 500},
		{"EXPIRED5", "fixed", 5, 0, false, "2026-01-31T00:00:00Z", nil},
	} {
		if _, err := tx.Exec(`INSERT INTO coupons (code, kind, value, min_subtotal_cents, members_only, valid_from, valid_until, max_redemptions) VALUES (?, ?, ?, ?, ?, '2026-01-01T00:00:00Z', ?, ?)
			ON CONFLICT (code) DO UPDATE SET kind = excluded.kind, value = excluded.value, min_subtotal_cents = excluded.min_subtotal_cents, members_only = excluded.members_only,
			valid_until = excluded.valid_until, max_redemptions = excluded.max_redemptions`, c.code, c.kind, c.value, c.min, c.members, c.until, c.limit); err != nil {
			return err
		}
	}
	for _, p := range []struct {
		version, days, fee int
		active             bool
		summary            string
	}{
		{1, 14, 0, false, "Unused items can be returned within 14 days of delivery."},
		{2, 30, 10, true, "Return within 30 days of delivery; a 10% restocking fee applies."},
	} {
		// A manager-created version 3 or later is left alone.
		if _, err := tx.Exec(`INSERT INTO return_policies (version, window_days, restocking_fee_percent, active, summary) VALUES (?, ?, ?, ?, ?)
			ON CONFLICT (version) DO UPDATE SET window_days = excluded.window_days, restocking_fee_percent = excluded.restocking_fee_percent, active = excluded.active, summary = excluded.summary`, p.version, p.days, p.fee, p.active, p.summary); err != nil {
			return err
		}
	}
	return nil
}

// sampleOrder gives Alice one delivered order so returns can be tried straight away.
func sampleOrder(tx *sql.Tx) error {
	alice, err := FindByEmail(tx, "alice@storefront.example")
	if err != nil {
		return err
	}
	if existing, err := OrdersForUser(tx, alice.ID); err != nil || len(existing) > 0 {
		return err
	}
	for _, item := range []struct {
		slug string
		qty  int64
	}{{"enamel-mug", 2}, {"dot-grid-notebook", 1}} {
		p, err := ProductBySlug(tx, item.slug)
		if err != nil {
			return err
		}
		if err := AddToCart(tx, UserOwner(alice.ID), alice, p.ID, item.qty); err != nil {
			return err
		}
	}
	addrs, err := Addresses(tx, alice.ID)
	if err != nil {
		return err
	}
	id, _, err := PlaceOrder(tx, alice, addrs[0].ID, "4242 4242 4242 4242", "seed-sample-order", "")
	if err != nil {
		return err
	}
	for range 3 {
		if _, err := AdvanceOrder(tx, id); err != nil {
			return err
		}
	}
	// The seeded order is already delivered: nothing is owed to its customer.
	return clearConfirmation(tx, id)
}
