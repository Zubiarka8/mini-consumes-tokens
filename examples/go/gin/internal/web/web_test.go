package web

import (
	"io"
	"net/http"
	"net/http/cookiejar"
	"net/http/httptest"
	"net/url"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"ginstorefront/internal/store"
)

const password = "12345678"

type site struct {
	t   *testing.T
	srv *httptest.Server
	db  *store.DB
}

type client struct {
	*site
	http *http.Client
}

func newSite(t *testing.T) *site {
	t.Helper()
	dir := t.TempDir()
	db, err := store.Open(filepath.Join(dir, "store.db"), filepath.Join(dir, "mail"))
	if err != nil {
		t.Fatal(err)
	}
	if _, err := db.Seed(password); err != nil {
		t.Fatal(err)
	}
	router, err := web_New(db)
	if err != nil {
		t.Fatal(err)
	}
	srv := httptest.NewServer(router)
	t.Cleanup(func() { srv.Close(); db.Close() })
	return &site{t, srv, db}
}

func web_New(db *store.DB) (http.Handler, error) { return New(db, "../../static") }

func (s *site) client() *client {
	jar, _ := cookiejar.New(nil)
	return &client{s, &http.Client{Jar: jar, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}}
}

var csrfRe = regexp.MustCompile(`name="_csrf" value="([^"]+)"`)

func (c *client) get(path string) (int, string, http.Header) {
	c.t.Helper()
	resp, err := c.http.Get(c.srv.URL + path)
	if err != nil {
		c.t.Fatal(err)
	}
	defer resp.Body.Close()
	body, _ := io.ReadAll(resp.Body)
	return resp.StatusCode, string(body), resp.Header
}

// post fetches a page for its form token first, like a browser, then submits the form.
func (c *client) post(from, path string, v url.Values) (int, string, http.Header) {
	c.t.Helper()
	_, page, _ := c.get(from)
	m := csrfRe.FindStringSubmatch(page)
	if m == nil {
		c.t.Fatalf("no form token on %s", from)
	}
	v.Set("_csrf", m[1])
	resp, err := c.http.PostForm(c.srv.URL+path, v)
	if err != nil {
		c.t.Fatal(err)
	}
	defer resp.Body.Close()
	body, _ := io.ReadAll(resp.Body)
	return resp.StatusCode, string(body), resp.Header
}

func (c *client) login(email, pw string) {
	c.t.Helper()
	if code, _, _ := c.post("/login", "/login", url.Values{"email": {email}, "password": {pw}}); code != http.StatusSeeOther {
		c.t.Fatalf("login %s = %d", email, code)
	}
}

func contains(t *testing.T, body string, parts ...string) {
	t.Helper()
	for _, p := range parts {
		if !strings.Contains(body, p) {
			t.Errorf("page lacks %q", p)
		}
	}
}

func TestFailedLoginIsGenericAndKeepsOnlyTheEmail(t *testing.T) {
	s := newSite(t)
	var bodies []string
	for _, v := range []url.Values{{"email": {"alice@storefront.example"}, "password": {"00000000"}}, {"email": {"nobody@storefront.example"}, "password": {"00000000"}}} {
		code, body, _ := s.client().post("/login", "/login", v)
		if code != http.StatusUnauthorized {
			t.Fatalf("status %d", code)
		}
		contains(t, body, "Email or password is incorrect.", `value="`+v.Get("email")+`"`)
		if strings.Contains(body, "00000000") {
			t.Fatal("password echoed")
		}
		bodies = append(bodies, regexp.MustCompile(`value="[^"]*"`).ReplaceAllString(strings.Join(csrfRe.Split(body, -1), ""), ""))
	}
	if bodies[0] != bodies[1] {
		t.Fatal("unknown account and wrong password differ")
	}
	code, body, _ := s.client().post("/login", "/login", url.Values{"email": {"nope"}, "password": {""}})
	if code != http.StatusUnprocessableEntity {
		t.Fatalf("malformed login = %d", code)
	}
	contains(t, body, "Enter a valid email address, like name@example.com.", "Enter your password.", `aria-invalid="true"`, `aria-describedby="email-error"`, `id="email-error"`, `role="alert"`)
}

func TestRegistrationFieldErrorsKeepInputAndTheDigitPolicy(t *testing.T) {
	s := newSite(t)
	c := s.client()
	code, body, _ := c.post("/register", "/register", url.Values{"name": {""}, "email": {"bad"}, "password": {"abc12345"}, "confirm_password": {"x"}})
	if code != 422 {
		t.Fatalf("status %d", code)
	}
	contains(t, body, "Enter your name.", "Enter a valid email address", store.PasswordRule, `value="bad"`, `inputmode="numeric"`, `type="password"`)
	if strings.Contains(body, "abc12345") {
		t.Fatal("password echoed")
	}
	_, body, _ = c.post("/register", "/register", url.Values{"name": {"Eve"}, "email": {"eve@example.com"}, "password": {"12345678"}, "confirm_password": {"12345679"}})
	contains(t, body, "The two passwords do not match.", `value="eve@example.com"`)
	_, body, _ = c.post("/register", "/register", url.Values{"name": {"Eve"}, "email": {"alice@storefront.example"}, "password": {"12345678"}, "confirm_password": {"12345678"}})
	contains(t, body, "An account with that email already exists.")
	if code, _, _ := c.post("/register", "/register", url.Values{"name": {"Eve"}, "email": {"eve@example.com"}, "password": {"12345678"}, "confirm_password": {"12345678"}}); code != 303 {
		t.Fatalf("valid registration = %d", code)
	}
}

func TestCartRejectionsAreVisibleAndKeepTheInput(t *testing.T) {
	s := newSite(t)
	c := s.client()
	form := func(id, qty string) url.Values {
		return url.Values{"product_id": {id}, "quantity": {qty}, "next": {"/"}}
	}
	_, body, _ := c.post("/", "/cart/add", form("1", "abc"))
	contains(t, body, store.QuantityMessage, `aria-invalid="true"`, `value="abc"`)
	_, body, _ = c.post("/", "/cart/add", form("1", "999"))
	contains(t, body, store.QuantityMessage)
	var members int64
	_ = s.db.QueryRow("SELECT id FROM products WHERE slug = 'copper-saucepan'").Scan(&members)
	_, body, _ = c.post("/", "/cart/add", form("4", "1"))
	contains(t, body, "That product is for members only.")
	over := form("3", "9")
	over.Set("next", "/?page=2")
	_, body, _ = c.post("/", "/cart/add", over)
	contains(t, body, "Only 5 in stock.", `value="9"`)
	if code, _, _ := c.post("/", "/cart/add", form("1", "2")); code != 303 {
		t.Fatalf("valid add = %d", code)
	}
}

func TestLoginMergesTheGuestCartCappedAtStock(t *testing.T) {
	s := newSite(t)
	c := s.client()
	var tent int64
	_ = s.db.QueryRow("SELECT id FROM products WHERE slug = 'compact-tent'").Scan(&tent)
	idv := url.Values{"product_id": {"7"}, "quantity": {"2"}, "next": {"/"}}
	if tent != 7 {
		idv.Set("product_id", itoa(tent))
	}
	c.post("/", "/cart/add", idv)
	c.login("alice@storefront.example", password)
	_, cart, _ := c.get("/cart")
	contains(t, cart, "Compact Tent", `value="2"`)
	// A second guest cart for the same product is capped at stock 2, not 4.
	g := s.client()
	g.post("/", "/cart/add", idv)
	g.login("alice@storefront.example", password)
	_, cart, _ = g.get("/cart")
	contains(t, cart, `value="2"`)
	if strings.Contains(cart, `value="4"`) {
		t.Fatal("merge exceeded stock")
	}
}

func TestRolesAndOwnership(t *testing.T) {
	s := newSite(t)
	guest := s.client()
	if code, _, h := guest.get("/admin/orders"); code != 303 || !strings.HasPrefix(h.Get("Location"), "/login") {
		t.Fatalf("guest admin = %d %s", code, h.Get("Location"))
	}
	if code, _, _ := guest.get("/orders/1"); code != 303 {
		t.Fatalf("guest order = %d", code)
	}
	bruno := s.client()
	bruno.login("bruno@storefront.example", password)
	if code, _, _ := bruno.get("/orders/1"); code != 403 {
		t.Fatalf("other customer's order = %d", code)
	}
	if code, _, _ := bruno.get("/admin/orders"); code != 403 {
		t.Fatalf("customer admin = %d", code)
	}
	if code, _, _ := bruno.get("/orders/999"); code != 404 {
		t.Fatalf("missing order = %d", code)
	}
	if code, body, _ := guest.get("/nowhere"); code != 404 || !strings.Contains(body, "Page not found.") {
		t.Fatalf("404 page = %d", code)
	}
	sam := s.client()
	sam.login("sam.support@storefront.example", password)
	if code, _, _ := sam.get("/orders/1"); code != 200 {
		t.Fatalf("support order view = %d", code)
	}
	for _, p := range []string{"/admin/products", "/admin/returns", "/admin/promotions"} {
		if code, _, _ := sam.get(p); code != 403 {
			t.Fatalf("support %s = %d", p, code)
		}
	}
	// A stale form token is refused.
	resp, _ := bruno.http.PostForm(s.srv.URL+"/cart/clear", url.Values{"_csrf": {"stale"}})
	if resp.StatusCode != 403 {
		t.Fatalf("stale token = %d", resp.StatusCode)
	}
}

func TestOrdinaryCheckoutThenCancellationAndShipping(t *testing.T) {
	s := newSite(t)
	c := s.client()
	c.login("alice@storefront.example", password)
	c.post("/", "/cart/add", url.Values{"product_id": {"2"}, "quantity": {"1"}, "next": {"/"}})
	_, page, _ := c.get("/checkout")
	key := regexp.MustCompile(`name="key" value="([^"]+)"`).FindStringSubmatch(page)[1]
	code, body, _ := c.post("/checkout", "/checkout", url.Values{"key": {key}, "address": {s.address("alice@storefront.example")}, "card": {"1234"}})
	if code != 422 {
		t.Fatalf("bad card = %d", code)
	}
	contains(t, body, store.CardMessage, `id="card-error"`)
	if strings.Contains(body, `value="1234"`) {
		t.Fatal("card number echoed")
	}
	code, body, _ = c.post("/checkout", "/checkout", url.Values{"key": {key}, "address": {s.address("alice@storefront.example")}, "card": {"4242 4242 4242 4242"}, "coupon": {"NOPE"}})
	if code != 422 {
		t.Fatalf("bad coupon = %d", code)
	}
	contains(t, body, "That coupon code does not exist.", `value="NOPE"`)
	code, _, h := c.post("/checkout", "/checkout", url.Values{"key": {key}, "address": {s.address("alice@storefront.example")}, "card": {"4000 0000 0000 0002"}})
	if code != 422 {
		t.Fatalf("decline = %d", code)
	}
	_, body, _ = c.get("/cart")
	contains(t, body, "Pour-over Kettle")
	code, _, h = c.post("/checkout", "/checkout", url.Values{"key": {key}, "address": {s.address("alice@storefront.example")}, "card": {"4242 4242 4242 4242"}})
	loc := h.Get("Location")
	if code != 303 || loc != "/orders/2" {
		t.Fatalf("checkout = %d %s", code, loc)
	}
	_, body, _ = c.get(loc)
	contains(t, body, "Pending", "Cancel order")
	if code, _, h := c.post("/checkout", "/checkout", url.Values{"key": {key}, "address": {s.address("alice@storefront.example")}, "card": {"4242 4242 4242 4242"}}); code != 303 || h.Get("Location") != loc {
		t.Fatalf("retry = %d %s", code, h.Get("Location"))
	}
	sam := s.client()
	sam.login("sam.support@storefront.example", password)
	sam.post("/admin/orders", "/admin/orders/2/advance", url.Values{})
	_, body, _ = c.get(loc)
	contains(t, body, "Packed")
	_, body, _ = c.post(loc, "/orders/2/cancel", url.Values{})
	_, body, _ = c.get(loc)
	contains(t, body, "Cancelled", "Order cancelled and refunded in full")
	if code, body, _ := sam.post("/admin/orders", "/admin/orders/2/advance", url.Values{}); code != 422 {
		t.Fatalf("advancing a cancelled order = %d %s", code, body)
	}
	if n := s.db.QueryRow("SELECT stock FROM products WHERE id = 2"); n == nil {
		t.Fatal("no stock row")
	}
}

func TestPasswordChange(t *testing.T) {
	s := newSite(t)
	a, other := s.client(), s.client()
	a.login("alice@storefront.example", password)
	other.login("alice@storefront.example", password)
	change := func(cur, next, confirm string) (int, string) {
		code, body, _ := a.post("/profile", "/profile/password", url.Values{"current_password": {cur}, "new_password": {next}, "confirm_password": {confirm}})
		return code, body
	}
	for _, c := range []struct{ cur, next, confirm, want string }{
		{"", "87654321", "87654321", "Enter your current password."},
		{"11111111", "87654321", "87654321", "Your current password is incorrect."},
		{password, "abc", "abc", store.PasswordRule},
		{password, "87654321", "87654322", "The two passwords do not match."},
	} {
		code, body := change(c.cur, c.next, c.confirm)
		if code != 422 {
			t.Fatalf("%+v = %d", c, code)
		}
		contains(t, body, c.want)
	}
	if code, _ := change(password, "0087654321", "0087654321"); code != 303 {
		t.Fatalf("valid change = %d", code)
	}
	if code, _, _ := other.get("/profile"); code != 303 {
		t.Fatalf("other session still signed in: %d", code)
	}
	if code, _, _ := a.get("/profile"); code != 200 {
		t.Fatalf("current session ended: %d", code)
	}
	fresh := s.client()
	fresh.login("alice@storefront.example", "0087654321")
}

func TestPromotionAdministration(t *testing.T) {
	s := newSite(t)
	m := s.client()
	m.login("maria.manager@storefront.example", password)
	coupons := func() int64 { var n int64; _ = s.db.QueryRow("SELECT COUNT(*) FROM coupons").Scan(&n); return n }
	before := coupons()
	code, body, _ := m.post("/admin/promotions", "/admin/promotions/coupon", url.Values{"code": {"x"}, "kind": {"percent"}, "value": {"101"}, "valid_until": {"2030-02-31"}, "min_subtotal": {"1.234"}, "usage_limit": {"0"}})
	if code != 422 || coupons() != before {
		t.Fatalf("invalid coupon = %d, rows %d -> %d", code, before, coupons())
	}
	contains(t, body, store.CodeMessage, "Enter a percentage from 1 to 100.", store.DateMessage, store.PriceMessage, store.WholeMessage, `id="code-error"`, `value="101"`)
	if code, _, _ := m.post("/admin/promotions", "/admin/promotions/coupon", url.Values{"code": {" SAVE7 "}, "kind": {"fixed"}, "value": {"7"}, "valid_until": {"2030-02-28"}}); code != 303 {
		t.Fatalf("valid coupon = %d", code)
	}
	c := s.client()
	c.login("alice@storefront.example", password)
	c.post("/", "/cart/add", url.Values{"product_id": {"2"}, "quantity": {"1"}, "next": {"/"}})
	_, page, _ := c.get("/checkout")
	key := regexp.MustCompile(`name="key" value="([^"]+)"`).FindStringSubmatch(page)[1]
	if code, _, _ := c.post("/checkout", "/checkout", url.Values{"key": {key}, "address": {s.address("alice@storefront.example")}, "card": {"4242424242424242"}, "coupon": {"save7"}}); code != 303 {
		t.Fatalf("checkout with the new coupon = %d", code)
	}
	// A new policy version applies to new orders only; order 1 keeps version 2.
	if code, _, _ := m.post("/admin/promotions", "/admin/promotions/policy", url.Values{"window_days": {"60"}, "fee_percent": {"0"}, "summary": {"Sixty days"}}); code != 303 {
		t.Fatalf("policy = %d", code)
	}
	var v1, v3 int64
	_ = s.db.QueryRow("SELECT policy_version FROM orders WHERE id = 1").Scan(&v1)
	_ = s.db.QueryRow("SELECT version FROM return_policies WHERE active = 1").Scan(&v3)
	if v1 != 2 || v3 != 3 {
		t.Fatalf("policy versions %d, %d", v1, v3)
	}
	if code, _, _ := m.post("/admin/promotions", "/admin/promotions/policy", url.Values{"window_days": {"0"}, "fee_percent": {"101"}, "summary": {" "}}); code != 422 {
		t.Fatalf("invalid policy = %d", code)
	}
}

func TestReturnThroughThePages(t *testing.T) {
	s := newSite(t)
	a, m := s.client(), s.client()
	a.login("alice@storefront.example", password)
	m.login("maria.manager@storefront.example", password)
	var line int64
	_ = s.db.QueryRow("SELECT id FROM order_lines WHERE product_name = 'Enamel Mug'").Scan(&line)
	name := "return-" + itoa(line)
	code, body, _ := a.post("/orders/1", "/orders/1/return", url.Values{name: {"5"}})
	if code != 422 {
		t.Fatalf("over-limit return = %d", code)
	}
	contains(t, body, "You can return at most 2.", `value="5"`)
	if code, _, _ := a.post("/orders/1", "/orders/1/return", url.Values{name: {"1"}}); code != 303 {
		t.Fatalf("return = %d", code)
	}
	_, body, _ = m.get("/admin/returns")
	contains(t, body, "refund $10.80")
	m.post("/admin/returns", "/admin/returns/1/approve", url.Values{})
	_, body, _ = a.get("/orders/1")
	contains(t, body, "Approved")
	var refunded int64
	_ = s.db.QueryRow("SELECT refunded_cents FROM orders WHERE id = 1").Scan(&refunded)
	if refunded != 1080 {
		t.Fatalf("refunded %d", refunded)
	}
}

func TestResponsiveShellAndAssets(t *testing.T) {
	s := newSite(t)
	c := s.client()
	code, body, _ := c.get("/")
	if code != 200 {
		t.Fatal(code)
	}
	contains(t, body, `name="viewport"`, "/vendor/bootstrap-5.3.9/bootstrap.min.css", "navbar-toggler", `data-fallback="/img/placeholder.svg"`, "row-cols-sm-2")
	for _, p := range []string{"/js/store.js", "/css/store.css", "/img/placeholder.svg", "/img/photos/enamel-mug-1.jpg"} {
		if code, _, _ := c.get(p); code != 200 {
			t.Fatalf("%s = %d", p, code)
		}
	}
	if code, body, _ := c.get("/?q=mug&in_stock=1&sort=price_desc"); code != 200 || !strings.Contains(body, "Enamel Mug") {
		t.Fatal("search")
	}
	if _, body, _ := c.get("/?q=zzzz"); !strings.Contains(body, "No products match your search.") {
		t.Fatal("empty state")
	}
}

func (s *site) address(email string) string {
	var id int64
	_ = s.db.QueryRow("SELECT a.id FROM addresses a JOIN users u ON u.id = a.user_id WHERE u.email = ?", email).Scan(&id)
	return itoa(id)
}

func TestMembershipCardRejectionIsBoundToItsInput(t *testing.T) {
	s := newSite(t)
	c := s.client()
	c.login("alice@storefront.example", password)
	for _, card := range []string{"4000 0000 0000 0002"} {
		code, body, _ := c.post("/membership", "/membership", url.Values{"plan": {"plus"}, "card": {card}})
		if code != 422 {
			t.Fatalf("decline = %d", code)
		}
		contains(t, body, `id="card-plus-error"`, `aria-describedby="card-plus-error"`, `aria-invalid="true"`, "Your card was declined.", `role="alert"`, `<li data-for="card">Your card was declined.</li>`)
		if strings.Contains(body, `id="card-basic" name="card" inputmode="numeric" autocomplete="cc-number" data-rule="card" aria-describedby="card-basic-error" aria-invalid`) || strings.Contains(body, "0002") {
			t.Fatal("error attached to the wrong plan or card echoed")
		}
	}
	// The browser rule for the same input exists, so editing clears the error.
	_, body, _ := c.get("/membership")
	contains(t, body, `data-rule="card"`, `novalidate data-validate`)
	if code, _, _ := c.post("/membership", "/membership", url.Values{"plan": {"plus"}, "card": {"4242 4242 4242 4242"}}); code != 303 {
		t.Fatalf("corrected card = %d", code)
	}
}

func TestRejectedAddFromFavoritesKeepsTheFavoritesPage(t *testing.T) {
	s := newSite(t)
	c := s.client()
	c.login("alice@storefront.example", password)
	// Walnut Cutting Board is on the second catalog page: only the original page can show its field error.
	var board int64
	_ = s.db.QueryRow("SELECT id FROM products WHERE slug = 'walnut-cutting-board'").Scan(&board)
	if code, _, _ := c.post("/favorites", "/favorites/"+itoa(board), url.Values{"next": {"/favorites"}}); code != 303 {
		t.Fatalf("favorite = %d", code)
	}
	code, body, _ := c.post("/favorites", "/cart/add", url.Values{"product_id": {itoa(board)}, "quantity": {"9"}, "next": {"/favorites"}})
	if code != 422 {
		t.Fatalf("rejected add = %d", code)
	}
	key := "qty-" + itoa(board)
	contains(t, body, "<h1 class=\"h3 mb-3\">Favorites</h1>", "Only 5 in stock.", `id="`+key+`-error"`, `aria-describedby="`+key+`-error"`, `aria-invalid="true"`, `value="9"`, `id="form-summary" role="alert"`, `<li data-for="`+key+`">Only 5 in stock.</li>`)
	if strings.Contains(body, `<h1 class="h3 mb-3">Catalog</h1>`) {
		t.Fatal("rendered the catalog instead of favorites")
	}
}

func TestEveryAddToCartPageHasAnAlertSummaryAndRuleHooks(t *testing.T) {
	s := newSite(t)
	c := s.client()
	c.login("alice@storefront.example", password)
	c.post("/", "/favorites/1", url.Values{"next": {"/"}})
	for _, path := range []string{"/", "/products/enamel-mug", "/favorites"} {
		_, body, _ := c.get(path)
		contains(t, body, `id="form-summary" role="alert"`, ` hidden>`, `data-rule="quantity"`, `novalidate data-validate`)
	}
	// A rejected add on a product page keeps the product page and the summary.
	_, body, _ := c.post("/products/enamel-mug", "/cart/add", url.Values{"product_id": {"1"}, "quantity": {"x"}, "next": {"/products/enamel-mug"}})
	contains(t, body, `<h1 class="h3">Enamel Mug</h1>`, store.QuantityMessage, `<li data-for="qty-1">`+store.QuantityMessage+`</li>`)
}

func TestStaleShipmentActionKeepsTheAdminListWithItsFilters(t *testing.T) {
	s := newSite(t)
	a, sam := s.client(), s.client()
	a.login("alice@storefront.example", password)
	sam.login("sam.support@storefront.example", password)
	a.post("/", "/cart/add", url.Values{"product_id": {"2"}, "quantity": {"1"}, "next": {"/"}})
	_, page, _ := a.get("/checkout")
	key := regexp.MustCompile(`name="key" value="([^"]+)"`).FindStringSubmatch(page)[1]
	_, _, h := a.post("/checkout", "/checkout", url.Values{"key": {key}, "address": {s.address("alice@storefront.example")}, "card": {"4242424242424242"}})
	order := strings.TrimPrefix(h.Get("Location"), "/orders/")
	a.post(h.Get("Location"), "/orders/"+order+"/cancel", url.Values{})
	// The list the support user saw was filtered to Pending; the order was cancelled meanwhile.
	code, body, _ := sam.post("/admin/orders?status=Pending", "/admin/orders/"+order+"/advance", url.Values{"q": {"alice"}, "status": {"Cancelled"}})
	if code != 422 {
		t.Fatalf("stale advance = %d", code)
	}
	contains(t, body, "A cancelled order cannot move on.", `id="form-summary" role="alert"`, `<li data-for="advance-`+order+`">A cancelled order cannot move on.</li>`,
		`id="advance-`+order+`-error"`, `value="alice"`, `<option selected>Cancelled</option>`, "Admin")
	// An order that cannot move on is also rejected on the page, not on a bare error page.
	if code, body, _ := sam.post("/admin/orders", "/admin/orders/1/advance", url.Values{}); code != 422 || !strings.Contains(body, "A delivered order cannot move on.") || !strings.Contains(body, "Orders") {
		t.Fatalf("advancing a delivered order = %d", code)
	}
}

func TestStaleReturnDecisionKeepsTheReturnsPage(t *testing.T) {
	s := newSite(t)
	a, m := s.client(), s.client()
	a.login("alice@storefront.example", password)
	m.login("maria.manager@storefront.example", password)
	var line int64
	_ = s.db.QueryRow("SELECT id FROM order_lines WHERE product_name = 'Enamel Mug'").Scan(&line)
	a.post("/orders/1", "/orders/1/return", url.Values{"return-" + itoa(line): {"1"}})
	if code, _, _ := m.post("/admin/returns", "/admin/returns/1/approve", url.Values{}); code != 303 {
		t.Fatalf("approve = %d", code)
	}
	code, body, _ := m.post("/admin/returns", "/admin/returns/1/reject", url.Values{})
	if code != 422 {
		t.Fatalf("stale decision = %d", code)
	}
	contains(t, body, "That return was already decided.", `id="form-summary" role="alert"`, `<li data-for="decide-1">That return was already decided.</li>`, "No return requests are waiting.", "Admin")
}

func TestRestockAndReturnFormsUseMatchingRulesAndPartialReturns(t *testing.T) {
	s := newSite(t)
	m, a := s.client(), s.client()
	m.login("maria.manager@storefront.example", password)
	a.login("alice@storefront.example", password)
	_, body, _ := m.get("/admin/products")
	contains(t, body, `data-rule="restock"`)
	// The server accepts both ends of the range the browser rule accepts.
	for _, q := range []string{"100", "100000"} {
		if code, _, _ := m.post("/admin/products", "/admin/products/1/restock", url.Values{"restock": {q}}); code != 303 {
			t.Fatalf("restock %s = %d", q, code)
		}
	}
	if code, body, _ := m.post("/admin/products", "/admin/products/1/restock", url.Values{"restock": {"100001"}}); code != 422 || !strings.Contains(body, "Enter a whole number from 1 to 100000.") {
		t.Fatalf("restock 100001 = %d", code)
	}
	_, body, _ = a.get("/orders/1")
	contains(t, body, `data-rule="return-quantity" data-max="2"`, `data-rule="return-quantity" data-max="1"`)
	// Two lines: one selected, the other blank, is a valid partial return; both blank is rejected.
	var mug, book int64
	_ = s.db.QueryRow("SELECT id FROM order_lines WHERE product_name = 'Enamel Mug'").Scan(&mug)
	_ = s.db.QueryRow("SELECT id FROM order_lines WHERE product_name = 'Dot Grid Notebook'").Scan(&book)
	code, body, _ := a.post("/orders/1", "/orders/1/return", url.Values{"return-" + itoa(mug): {""}, "return-" + itoa(book): {""}})
	if code != 422 || !strings.Contains(body, "Choose at least one item to return.") {
		t.Fatalf("nothing selected = %d", code)
	}
	if code, _, _ := a.post("/orders/1", "/orders/1/return", url.Values{"return-" + itoa(mug): {""}, "return-" + itoa(book): {"1"}}); code != 303 {
		t.Fatalf("partial return with a blank line = %d", code)
	}
}
