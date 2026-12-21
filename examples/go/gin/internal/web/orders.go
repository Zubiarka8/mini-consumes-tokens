package web

import (
	"net/http"
	"net/url"
	"strconv"

	"github.com/gin-gonic/gin"

	"ginstorefront/internal/models"
	"ginstorefront/internal/store"
)

func (a *App) checkoutData(c *gin.Context, key string) (gin.H, error) {
	d := a.view(c)
	lines, err := store.CartLines(a.DB, owner(c))
	if err != nil {
		return nil, err
	}
	quote, err := store.MakeQuote(a.DB, userOf(c), lines, "")
	if err != nil {
		return nil, err
	}
	addrs, err := store.Addresses(a.DB, userOf(c).ID)
	d["lines"], d["quote"], d["addresses"], d["key"] = lines, quote, addrs, key
	return d, err
}

func (a *App) checkoutForm(c *gin.Context) {
	d, err := a.checkoutData(c, store.RandomToken())
	if err != nil {
		a.fail(c, err)
		return
	}
	a.render(c, http.StatusOK, "checkout", d)
}

func (a *App) checkout(c *gin.Context) {
	user := userOf(c)
	address, _ := strconv.ParseInt(c.PostForm("address"), 10, 64)
	key := c.PostForm("key")
	if key == "" {
		a.errorPage(c, http.StatusUnprocessableEntity, "The checkout form is incomplete. Reload the page and try again.")
		return
	}
	id, mailFailed, err := a.DB.Checkout(user, address, c.PostForm("card"), key, c.PostForm("coupon"))
	if err != nil {
		d, derr := a.checkoutData(c, key)
		if derr != nil {
			a.fail(c, derr)
			return
		}
		d["values"] = formValues(c, "address", "coupon") // the card number is never echoed
		a.reject(c, http.StatusUnprocessableEntity, "checkout", d, err)
		return
	}
	if mailFailed {
		a.flash(c, "Your order #"+strconv.FormatInt(id, 10)+" is confirmed and paid, but we could not save its confirmation email. Your order is safe: please do not order again. Support can resend the email.")
	} else {
		a.flash(c, "Your order #"+strconv.FormatInt(id, 10)+" is confirmed and paid.")
	}
	c.Redirect(http.StatusSeeOther, "/orders/"+strconv.FormatInt(id, 10))
}

func (a *App) orders(c *gin.Context) {
	d := a.view(c)
	list, err := store.OrdersForUser(a.DB, userOf(c).ID)
	if err != nil {
		a.fail(c, err)
		return
	}
	d["orders"] = list
	a.render(c, http.StatusOK, "orders", d)
}

// loadOrder answers 404 for a missing order and 403 for another customer's order; support and managers see every order.
func (a *App) loadOrder(c *gin.Context, staffAllowed bool) (*models.Order, bool) {
	id, _ := strconv.ParseInt(c.Param("id"), 10, 64)
	o, err := store.FindOrder(a.DB, id)
	switch {
	case err != nil:
		a.fail(c, err)
	case o == nil:
		a.errorPage(c, http.StatusNotFound, "That order does not exist.")
	case o.UserID != userOf(c).ID && !(staffAllowed && userOf(c).IsStaff()):
		a.errorPage(c, http.StatusForbidden, "You do not have access to that order.")
	default:
		return o, true
	}
	return nil, false
}

func (a *App) orderData(c *gin.Context, o *models.Order) (gin.H, error) {
	d := a.view(c)
	reqs, err := store.ReturnRequests(a.DB, o.ID, false)
	d["order"], d["returns"], d["mail_pending"] = o, reqs, store.ConfirmationPending(a.DB, o.ID)
	d["can_cancel"] = o.UserID == userOf(c).ID && (o.Status == models.StatusPending || o.Status == models.StatusPacked)
	d["can_return"] = o.UserID == userOf(c).ID && o.Status == models.StatusDelivered
	return d, err
}

func (a *App) order(c *gin.Context) {
	o, ok := a.loadOrder(c, true)
	if !ok {
		return
	}
	d, err := a.orderData(c, o)
	if err != nil {
		a.fail(c, err)
		return
	}
	a.render(c, http.StatusOK, "order", d)
}

func (a *App) cancel(c *gin.Context) {
	o, ok := a.loadOrder(c, false)
	if !ok {
		return
	}
	if err := a.DB.Tx(func(tx *sqlTx) error { return store.CancelOrder(tx, o.ID) }); err != nil {
		a.rejectOrder(c, o, err, nil)
		return
	}
	a.flash(c, "Order cancelled and refunded in full.")
	c.Redirect(http.StatusSeeOther, "/orders/"+strconv.FormatInt(o.ID, 10))
}

func (a *App) rejectOrder(c *gin.Context, o *models.Order, err error, values form) {
	fresh, _ := store.FindOrder(a.DB, o.ID)
	d, derr := a.orderData(c, fresh)
	if derr != nil {
		a.fail(c, derr)
		return
	}
	if values != nil {
		d["values"] = values
	}
	a.reject(c, http.StatusUnprocessableEntity, "order", d, err)
}

func (a *App) returnItems(c *gin.Context) {
	o, ok := a.loadOrder(c, false)
	if !ok {
		return
	}
	quantities, values := map[int64]string{}, form{}
	for _, l := range o.Lines {
		name := "return-" + strconv.FormatInt(l.ID, 10)
		quantities[l.ID], values[name] = c.PostForm(name), c.PostForm(name)
	}
	if err := a.DB.Tx(func(tx *sqlTx) error { _, err := store.RequestReturn(tx, o.ID, quantities); return err }); err != nil {
		a.rejectOrder(c, o, err, values)
		return
	}
	a.flash(c, "Return requested. A manager will review it.")
	c.Redirect(http.StatusSeeOther, "/orders/"+strconv.FormatInt(o.ID, 10))
}

func (a *App) adminOrdersData(c *gin.Context, text, state string) (gin.H, error) {
	d := a.view(c)
	list, err := store.SearchOrders(a.DB, text, state)
	d["orders"], d["filter"] = list, map[string]string{"q": text, "status": state}
	d["statuses"] = []string{models.StatusPending, models.StatusPacked, models.StatusInTransit, models.StatusDelivered, models.StatusCancelled}
	return d, err
}

func (a *App) adminOrders(c *gin.Context) {
	d, err := a.adminOrdersData(c, c.Query("q"), c.Query("status"))
	if err != nil {
		a.fail(c, err)
		return
	}
	a.render(c, http.StatusOK, "admin-orders", d)
}

// advance keeps the admin list open when a move is rejected: the message sits beside that order's button and the
// search filters, posted back as hidden fields, are kept.
func (a *App) advance(c *gin.Context) {
	id, _ := strconv.ParseInt(c.Param("id"), 10, 64)
	text, state := c.PostForm("q"), c.PostForm("status")
	var next string
	err := a.DB.Tx(func(tx *sqlTx) error { var e error; next, e = store.AdvanceOrder(tx, id); return e })
	if err != nil {
		d, derr := a.adminOrdersData(c, text, state)
		if derr != nil {
			a.fail(c, derr)
			return
		}
		a.reject(c, http.StatusUnprocessableEntity, "admin-orders", d, onField(err, "advance-"+strconv.FormatInt(id, 10)))
		return
	}
	a.flash(c, "Order #"+strconv.FormatInt(id, 10)+" is now "+next+".")
	c.Redirect(http.StatusSeeOther, "/admin/orders?"+url.Values{"q": {text}, "status": {state}}.Encode())
}

func (a *App) adminProductsData(c *gin.Context) (gin.H, error) {
	d := a.view(c)
	products, err := store.AllProducts(a.DB)
	d["products"] = products
	return d, err
}

func (a *App) adminProducts(c *gin.Context) {
	d, err := a.adminProductsData(c)
	if err != nil {
		a.fail(c, err)
		return
	}
	a.render(c, http.StatusOK, "admin-products", d)
}

func (a *App) productAction(c *gin.Context, ok, field string, run func(tx *sqlTx, id int64) error) {
	id, _ := strconv.ParseInt(c.Param("id"), 10, 64)
	if err := a.DB.Tx(func(tx *sqlTx) error { return run(tx, id) }); err != nil {
		d, derr := a.adminProductsData(c)
		if derr != nil {
			a.fail(c, derr)
			return
		}
		d["values"] = form{field + "-" + c.Param("id"): c.PostForm(field)}
		a.reject(c, http.StatusUnprocessableEntity, "admin-products", d, err)
		return
	}
	a.flash(c, ok)
	c.Redirect(http.StatusSeeOther, "/admin/products")
}

func (a *App) restock(c *gin.Context) {
	a.productAction(c, "Stock added.", "restock", func(tx *sqlTx, id int64) error { return store.Restock(tx, id, c.PostForm("restock")) })
}

func (a *App) price(c *gin.Context) {
	a.productAction(c, "Price saved. Placed orders keep their prices.", "price", func(tx *sqlTx, id int64) error { return store.SetPrice(tx, id, c.PostForm("price")) })
}

func (a *App) adminReturnsData(c *gin.Context) (gin.H, error) {
	d := a.view(c)
	reqs, err := store.ReturnRequests(a.DB, 0, true)
	d["returns"] = reqs
	return d, err
}

func (a *App) adminReturns(c *gin.Context) {
	d, err := a.adminReturnsData(c)
	if err != nil {
		a.fail(c, err)
		return
	}
	a.render(c, http.StatusOK, "admin-returns", d)
}

// decide keeps the returns list open on a rejection, such as a request that was already decided.
func (a *App) decide(approve bool) gin.HandlerFunc {
	return func(c *gin.Context) {
		id, _ := strconv.ParseInt(c.Param("id"), 10, 64)
		if err := a.DB.Tx(func(tx *sqlTx) error { return store.DecideReturn(tx, id, approve) }); err != nil {
			d, derr := a.adminReturnsData(c)
			if derr != nil {
				a.fail(c, derr)
				return
			}
			a.reject(c, http.StatusUnprocessableEntity, "admin-returns", d, onField(err, "decide-"+strconv.FormatInt(id, 10)))
			return
		}
		a.flash(c, "Return decided.")
		c.Redirect(http.StatusSeeOther, "/admin/returns")
	}
}

func (a *App) promotionsData(c *gin.Context) (gin.H, error) {
	d := a.view(c)
	coupons, err := store.Coupons(a.DB)
	if err != nil {
		return nil, err
	}
	policies, err := store.Policies(a.DB)
	d["coupons"], d["policies"] = coupons, policies
	return d, err
}

func (a *App) adminPromotions(c *gin.Context) {
	d, err := a.promotionsData(c)
	if err != nil {
		a.fail(c, err)
		return
	}
	a.render(c, http.StatusOK, "admin-promotions", d)
}

// promotionAction renders the per-field messages the store collected, or redirects after success.
func (a *App) promotionAction(c *gin.Context, ok string, keep []string, run func(tx *sqlTx) (map[string]string, error)) {
	var errs map[string]string
	err := a.DB.Tx(func(tx *sqlTx) error { var e error; errs, e = run(tx); return e })
	if err == nil {
		a.flash(c, ok)
		c.Redirect(http.StatusSeeOther, "/admin/promotions")
		return
	}
	d, derr := a.promotionsData(c)
	if derr != nil {
		a.fail(c, derr)
		return
	}
	d["values"] = formValues(c, keep...)
	if len(errs) > 0 {
		d["errors"] = errs
		a.render(c, http.StatusUnprocessableEntity, "admin-promotions", d)
		return
	}
	a.reject(c, http.StatusUnprocessableEntity, "admin-promotions", d, err)
}

func (a *App) createCoupon(c *gin.Context) {
	a.promotionAction(c, "Coupon created.", []string{"code", "kind", "value", "min_subtotal", "valid_until", "usage_limit", "members_only"}, func(tx *sqlTx) (map[string]string, error) {
		return store.CreateCoupon(tx, store.CouponInput{Code: c.PostForm("code"), Kind: c.PostForm("kind"), Value: c.PostForm("value"),
			MinSubtotal: c.PostForm("min_subtotal"), ValidUntil: c.PostForm("valid_until"), Limit: c.PostForm("usage_limit"), MembersOnly: c.PostForm("members_only") == "1"})
	})
}

func (a *App) createPolicy(c *gin.Context) {
	a.promotionAction(c, "Return policy saved as the active version.", []string{"window_days", "fee_percent", "summary"}, func(tx *sqlTx) (map[string]string, error) {
		return store.CreatePolicy(tx, c.PostForm("window_days"), c.PostForm("fee_percent"), c.PostForm("summary"))
	})
}
