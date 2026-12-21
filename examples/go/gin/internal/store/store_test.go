package store

import (
	"database/sql"
	"fmt"
	"os"
	"path/filepath"
	"sync"
	"testing"
)

const demoPassword = "12345678"

func seeded(t *testing.T) *DB {
	t.Helper()
	dir := t.TempDir()
	db, err := Open(filepath.Join(dir, "store.db"), filepath.Join(dir, "mail"))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { db.Close() })
	if _, err := db.Seed(demoPassword); err != nil {
		t.Fatal(err)
	}
	return db
}

func count(t *testing.T, q Querier, query string, args ...any) int64 {
	t.Helper()
	var n int64
	if err := q.QueryRow(query, args...).Scan(&n); err != nil {
		t.Fatal(err)
	}
	return n
}

func productID(t *testing.T, db *DB, slug string) int64 {
	t.Helper()
	p, err := ProductBySlug(db, slug)
	if err != nil || p == nil {
		t.Fatalf("product %s: %v", slug, err)
	}
	return p.ID
}

func addToCart(t *testing.T, db *DB, u *User, slug string, qty int64) {
	t.Helper()
	if err := db.Tx(func(tx *sql.Tx) error { return AddToCart(tx, UserOwner(u.ID), u, productID(t, db, slug), qty) }); err != nil {
		t.Fatal(err)
	}
}

func TestSeedIsRepeatableAndRefusesWeakPasswords(t *testing.T) {
	db := seeded(t)
	before := count(t, db, "SELECT COUNT(*) FROM products") * 1000
	if _, err := db.Seed(demoPassword); err != nil {
		t.Fatal(err)
	}
	if got := count(t, db, "SELECT COUNT(*) FROM products") * 1000; got != before || before != 12000 {
		t.Fatalf("products: %d then %d", before/1000, got/1000)
	}
	if n := count(t, db, "SELECT COUNT(*) FROM orders"); n != 1 {
		t.Fatalf("seed orders = %d", n)
	}
	for _, bad := range []string{"1234567", "1234abcd", "١٢٣٤٥٦٧٨", "1234 5678"} {
		if _, err := db.Seed(bad); err == nil {
			t.Fatalf("password %q accepted", bad)
		}
	}
	generated, err := db.Seed("")
	if err != nil || !IsValidPassword(generated) {
		t.Fatalf("generated password %q: %v", generated, err)
	}
}

func TestConcurrentCheckoutsOfTheLastUnitSellItOnce(t *testing.T) {
	db := seeded(t)
	pen := productID(t, db, "fountain-pen")
	if _, err := db.Exec("UPDATE products SET stock = 1 WHERE id = ?", pen); err != nil {
		t.Fatal(err)
	}
	const buyers = 6
	users := make([]*User, buyers)
	addr := make([]int64, buyers)
	for i := range users {
		err := db.Tx(func(tx *sql.Tx) error {
			u, err := Register(tx, "Buyer", fmt.Sprintf("buyer%d@example.com", i), demoPassword, RoleCustomer)
			if err != nil {
				return err
			}
			users[i] = u
			return AddAddress(tx, u.ID, "1 Test Road", "Testville", "10000")
		})
		if err != nil {
			t.Fatal(err)
		}
		a, _ := Addresses(db, users[i].ID)
		addr[i] = a[0].ID
		// Stock was 12 when the carts were filled in a real shop; the cart check ran before the race.
		if _, err := db.Exec("INSERT INTO cart_items (owner, product_id, quantity) VALUES (?, ?, 1)", UserOwner(users[i].ID), pen); err != nil {
			t.Fatal(err)
		}
	}
	var wg sync.WaitGroup
	start := make(chan struct{})
	results := make([]error, buyers)
	for i := range users {
		wg.Add(1)
		go func() {
			defer wg.Done()
			<-start
			_, _, results[i] = db.Checkout(users[i], addr[i], "4242 4242 4242 4242", fmt.Sprintf("key-%d", i), "")
		}()
	}
	close(start)
	wg.Wait()
	wins := 0
	for i, err := range results {
		if err == nil {
			wins++
		} else if err.Error() != "Not enough stock for Fountain Pen." {
			t.Fatalf("buyer %d: %v", i, err)
		} else if n := count(t, db, "SELECT COUNT(*) FROM cart_items WHERE owner = ?", UserOwner(users[i].ID)); n != 1 {
			t.Fatalf("loser %d lost the cart", i)
		}
	}
	if wins != 1 {
		t.Fatalf("%d buyers won the last unit", wins)
	}
	if stock := count(t, db, "SELECT stock FROM products WHERE id = ?", pen); stock != 0 {
		t.Fatalf("stock = %d", stock)
	}
	if sum := count(t, db, "SELECT SUM(delta) FROM stock_movements WHERE product_id = ? AND reason = 'sale'", pen); sum != -1 {
		t.Fatalf("sale movements sum to %d", sum)
	}
}

func TestDeclinedCardRollsBackEverythingAndRetryReturnsTheFirstOrder(t *testing.T) {
	db := seeded(t)
	alice, _ := FindByEmail(db, "alice@storefront.example")
	addrs, _ := Addresses(db, alice.ID)
	addToCart(t, db, alice, "wool-beanie", 2)
	stock := count(t, db, "SELECT stock FROM products WHERE slug = 'wool-beanie'")
	orders, movements := count(t, db, "SELECT COUNT(*) FROM orders"), count(t, db, "SELECT COUNT(*) FROM stock_movements")

	_, _, err := db.Checkout(alice, addrs[0].ID, "4000 0000 0000 0002", "k1", "WELCOME10")
	if err == nil || err.Error() != "Your card was declined." {
		t.Fatalf("decline = %v", err)
	}
	if count(t, db, "SELECT stock FROM products WHERE slug = 'wool-beanie'") != stock ||
		count(t, db, "SELECT COUNT(*) FROM orders") != orders || count(t, db, "SELECT COUNT(*) FROM stock_movements") != movements ||
		count(t, db, "SELECT COUNT(*) FROM coupon_uses") != 0 || count(t, db, "SELECT COUNT(*) FROM pending_confirmations") != 0 ||
		count(t, db, "SELECT COUNT(*) FROM cart_items WHERE owner = ?", UserOwner(alice.ID)) != 1 {
		t.Fatal("a declined checkout left rows behind")
	}

	first, _, err := db.Checkout(alice, addrs[0].ID, "4242 4242 4242 4242", "k2", "WELCOME10")
	if err != nil {
		t.Fatal(err)
	}
	again, _, err := db.Checkout(alice, addrs[0].ID, "4242 4242 4242 4242", "k2", "WELCOME10")
	if err != nil || again != first {
		t.Fatalf("retry = %d, %v; want %d", again, err, first)
	}
	if n := count(t, db, "SELECT COUNT(*) FROM orders"); n != orders+1 {
		t.Fatalf("orders = %d", n)
	}
	if n := count(t, db, "SELECT COUNT(*) FROM stock_movements WHERE reference = 'checkout' AND product_id = (SELECT id FROM products WHERE slug = 'wool-beanie')"); n != 1 {
		t.Fatalf("sale movements = %d", n)
	}
	// The same form key is unique per customer, not global.
	bruno, _ := FindByEmail(db, "bruno@storefront.example")
	baddr, _ := Addresses(db, bruno.ID)
	addToCart(t, db, bruno, "enamel-mug", 1)
	other, _, err := db.Checkout(bruno, baddr[0].ID, "4242 4242 4242 4242", "k2", "")
	if err != nil || other == first {
		t.Fatalf("second customer with the same key: %d, %v", other, err)
	}
}

func TestReturnsRefundProRataMinusFeeAndRestock(t *testing.T) {
	db := seeded(t)
	var lineID int64
	if err := db.QueryRow("SELECT id FROM order_lines WHERE product_name = 'Enamel Mug'").Scan(&lineID); err != nil {
		t.Fatal(err)
	}
	stock := count(t, db, "SELECT stock FROM products WHERE slug = 'enamel-mug'")
	var reqID int64
	err := db.Tx(func(tx *sql.Tx) error {
		var err error
		reqID, err = RequestReturn(tx, 1, map[int64]string{lineID: "1"})
		return err
	})
	if err != nil {
		t.Fatal(err)
	}
	if refund := count(t, db, "SELECT refund_cents FROM return_requests WHERE id = ?", reqID); refund != 1080 {
		t.Fatalf("refund = %d, want 1080 (1200 minus the 10%% fee)", refund)
	}
	over := db.Tx(func(tx *sql.Tx) error { _, err := RequestReturn(tx, 1, map[int64]string{lineID: "2"}); return err })
	if over == nil {
		t.Fatal("returned more than remained")
	}
	if err := db.Tx(func(tx *sql.Tx) error { return DecideReturn(tx, reqID, true) }); err != nil {
		t.Fatal(err)
	}
	if got := count(t, db, "SELECT stock FROM products WHERE slug = 'enamel-mug'"); got != stock+1 {
		t.Fatalf("stock %d -> %d", stock, got)
	}
	// The window of the policy stored on the order (v2, 30 days) applies even after a longer v3 is published.
	if _, err := db.Exec("UPDATE orders SET delivered_at = strftime('%Y-%m-%dT%H:%M:%SZ','now','-31 days') WHERE id = 1"); err != nil {
		t.Fatal(err)
	}
	late := db.Tx(func(tx *sql.Tx) error { _, err := RequestReturn(tx, 1, map[int64]string{lineID: "1"}); return err })
	if late == nil {
		t.Fatal("return accepted after the window")
	}
}

func TestConfirmationFailureKeepsTheOrderAndIsRecovered(t *testing.T) {
	db := seeded(t)
	if err := os.WriteFile(db.MailDir, []byte("not a directory"), 0o644); err != nil {
		t.Fatal(err)
	}
	alice, _ := FindByEmail(db, "alice@storefront.example")
	addrs, _ := Addresses(db, alice.ID)
	addToCart(t, db, alice, "enamel-mug", 1)
	id, mailFailed, err := db.Checkout(alice, addrs[0].ID, "4242 4242 4242 4242", "mail-1", "")
	if err != nil || !mailFailed {
		t.Fatalf("checkout = %d, mailFailed %v, %v", id, mailFailed, err)
	}
	if !ConfirmationPending(db, id) {
		t.Fatal("no pending record for the failed delivery")
	}
	_ = os.Remove(db.MailDir)
	// A retry of the same form re-runs the delivery without a second order or charge.
	again, mailFailed, err := db.Checkout(alice, addrs[0].ID, "4242 4242 4242 4242", "mail-1", "")
	if err != nil || mailFailed || again != id {
		t.Fatalf("retry = %d, %v, %v", again, mailFailed, err)
	}
	want := confirmationBody(id, alice.Email)
	if got, _ := os.ReadFile(filepath.Join(db.MailDir, fmt.Sprintf("order-%d.txt", id))); string(got) != want {
		t.Fatalf("mail file = %q", got)
	}
	if ConfirmationPending(db, id) || count(t, db, "SELECT COUNT(*) FROM orders WHERE user_id = ?", alice.ID) != 2 {
		t.Fatal("pending row or order count wrong after recovery")
	}
}

func TestRestartRecoversAPendingConfirmation(t *testing.T) {
	db := seeded(t)
	if _, err := db.Exec("INSERT INTO pending_confirmations (order_id, email, error) VALUES (1, 'alice@storefront.example', ?)", queued); err != nil {
		t.Fatal(err)
	}
	if ok, bad := db.RecoverConfirmations(); ok != 1 || bad != 0 {
		t.Fatalf("recovered %d, failing %d", ok, bad)
	}
	if _, err := os.Stat(filepath.Join(db.MailDir, "order-1.txt")); err != nil {
		t.Fatal(err)
	}
}

func TestGuestCartMergeIsCappedAtStock(t *testing.T) {
	db := seeded(t)
	alice, _ := FindByEmail(db, "alice@storefront.example")
	tent := productID(t, db, "compact-tent") // stock 2
	if err := db.Tx(func(tx *sql.Tx) error {
		if _, err := tx.Exec("INSERT INTO cart_items (owner, product_id, quantity) VALUES ('g:abc', ?, 2), (?, ?, 2)", tent, UserOwner(alice.ID), tent); err != nil {
			return err
		}
		return MergeGuestCart(tx, "g:abc", alice)
	}); err != nil {
		t.Fatal(err)
	}
	if q := count(t, db, "SELECT quantity FROM cart_items WHERE owner = ? AND product_id = ?", UserOwner(alice.ID), tent); q != 2 {
		t.Fatalf("merged quantity = %d, want capped at stock 2", q)
	}
	if n := count(t, db, "SELECT COUNT(*) FROM cart_items WHERE owner = 'g:abc'"); n != 0 {
		t.Fatal("guest cart not emptied")
	}
}

func TestPricesParseOneAndTwoDigitFractionsInCents(t *testing.T) {
	for in, want := range map[string]int64{"12": 1200, "12.5": 1250, "12.50": 1250, "12.05": 1205, "0.5": 50, "0.05": 5, " 7.9 ": 790, "999999.99": 99999999} {
		if got, ok := ParsePrice(in); !ok || got != want {
			t.Errorf("ParsePrice(%q) = %d, %v; want %d", in, got, ok, want)
		}
	}
	for _, bad := range []string{"", ".5", "12.", "12.345", "0", "0.0", "1e3", "-1", "1 2", "1,5", "1234567"} {
		if _, ok := ParsePrice(bad); ok {
			t.Errorf("ParsePrice(%q) accepted", bad)
		}
	}
}

func TestPersistedPriceAndCouponMinimumKeepTheTypedFraction(t *testing.T) {
	db := seeded(t)
	mug := productID(t, db, "enamel-mug")
	for in, want := range map[string]int64{"12.5": 1250, "0.5": 50, "3.05": 305} {
		if err := db.Tx(func(tx *sql.Tx) error { return SetPrice(tx, mug, in) }); err != nil {
			t.Fatal(err)
		}
		if got := count(t, db, "SELECT price_cents FROM products WHERE id = ?", mug); got != want {
			t.Errorf("price %q stored as %d, want %d", in, got, want)
		}
	}
	for i, c := range []struct {
		min  string
		want int64
	}{{"12.5", 1250}, {"0.5", 50}} {
		code := fmt.Sprintf("MIN%d", i+1)
		err := db.Tx(func(tx *sql.Tx) error {
			_, err := CreateCoupon(tx, CouponInput{Code: code, Kind: "fixed", Value: "1", MinSubtotal: c.min, ValidUntil: "2030-02-28"})
			return err
		})
		if err != nil {
			t.Fatal(err)
		}
		if got := count(t, db, "SELECT min_subtotal_cents FROM coupons WHERE code = ?", code); got != c.want {
			t.Errorf("minimum %q stored as %d, want %d", c.min, got, c.want)
		}
	}
}
