package web

import (
	"net/http"
	"net/url"
	"strconv"
	"strings"

	"github.com/gin-gonic/gin"

	"ginstorefront/internal/store"
)

func (a *App) catalogData(c *gin.Context, query url.Values) (gin.H, error) {
	d := a.view(c)
	page, _ := strconv.Atoi(query.Get("page"))
	f := store.Filter{Q: query.Get("q"), Category: query.Get("category"), Sort: query.Get("sort"), InStock: query.Get("in_stock") == "1", Page: page}
	products, pages, err := store.Search(a.DB, f)
	if err != nil {
		return nil, err
	}
	cats, err := store.Categories(a.DB)
	if err != nil {
		return nil, err
	}
	d["products"], d["pages"], d["page"], d["categories"] = products, pages, max(page, 1), cats
	d["filter"] = map[string]string{"q": f.Q, "category": f.Category, "sort": f.Sort, "in_stock": query.Get("in_stock")}
	d["favorites"] = a.favoriteIDs(c)
	d["pagelist"] = pageNumbers(pages)
	return d, nil
}

func pageNumbers(n int) []int {
	out := make([]int, n)
	for i := range out {
		out[i] = i + 1
	}
	return out
}

func (a *App) favoriteIDs(c *gin.Context) map[int64]bool {
	if u := userOf(c); u != nil {
		if ids, err := store.FavoriteIDs(a.DB, u.ID); err == nil {
			return ids
		}
	}
	return map[int64]bool{}
}

func (a *App) catalog(c *gin.Context) {
	d, err := a.catalogData(c, c.Request.URL.Query())
	if err != nil {
		a.fail(c, err)
		return
	}
	a.render(c, http.StatusOK, "catalog", d)
}

func (a *App) productData(c *gin.Context, slug string) (gin.H, bool, error) {
	p, err := store.ProductBySlug(a.DB, slug)
	if err != nil || p == nil {
		return nil, false, err
	}
	d := a.view(c)
	d["product"], d["favorites"] = p, a.favoriteIDs(c)
	return d, true, nil
}

func (a *App) product(c *gin.Context) {
	d, found, err := a.productData(c, c.Param("slug"))
	switch {
	case err != nil:
		a.fail(c, err)
	case !found:
		a.errorPage(c, http.StatusNotFound, "That product does not exist.")
	default:
		a.render(c, http.StatusOK, "product", d)
	}
}

func (a *App) cartData(c *gin.Context) (gin.H, error) {
	d := a.view(c)
	lines, err := store.CartLines(a.DB, owner(c))
	if err != nil {
		return nil, err
	}
	quote, err := store.MakeQuote(a.DB, userOf(c), lines, "")
	if err != nil {
		return nil, err
	}
	d["lines"], d["quote"] = lines, quote
	return d, nil
}

func (a *App) cart(c *gin.Context) {
	d, err := a.cartData(c)
	if err != nil {
		a.fail(c, err)
		return
	}
	a.render(c, http.StatusOK, "cart", d)
}

// cartAdd re-renders the page the form came from when the server rejects the quantity or the stock.
func (a *App) cartAdd(c *gin.Context) {
	id, _ := strconv.ParseInt(c.PostForm("product_id"), 10, 64)
	key := "qty-" + strconv.FormatInt(id, 10)
	next := localPath(c.PostForm("next"), "/")
	// fail renders the page the form came from again, with the message beside its input and the typed quantity kept.
	fail := func(msg string) {
		var d gin.H
		var derr error
		page := "catalog"
		u, _ := url.Parse(next)
		if slug, ok := strings.CutPrefix(u.Path, "/products/"); ok {
			var found bool
			if d, found, derr = a.productData(c, slug); found {
				page = "product"
			}
		}
		switch {
		case page == "product":
		case u.Path == "/favorites" && userOf(c) != nil:
			d, derr = a.favoritesData(c)
			page = "favorites"
		default:
			d, derr = a.catalogData(c, u.Query())
		}
		if derr != nil {
			a.fail(c, derr)
			return
		}
		d["errors"], d["values"] = map[string]string{key: msg}, form{"product_id": c.PostForm("product_id"), "quantity": c.PostForm("quantity")}
		a.render(c, http.StatusUnprocessableEntity, page, d)
	}
	qty, ok := store.ParseQuantity(c.PostForm("quantity"), false)
	if !ok {
		fail(store.QuantityMessage)
		return
	}
	err := a.DB.Tx(func(tx *sqlTx) error { return store.AddToCart(tx, owner(c), userOf(c), id, qty) })
	if err != nil {
		if msg, field := fieldOf(err); field == key {
			fail(msg)
		} else {
			a.fail(c, err)
		}
		return
	}
	a.flash(c, "Added to your cart.")
	c.Redirect(http.StatusSeeOther, next)
}

func (a *App) cartUpdate(c *gin.Context) {
	id, _ := strconv.ParseInt(c.PostForm("product_id"), 10, 64)
	key := "qty-" + strconv.FormatInt(id, 10)
	qty, ok := store.ParseQuantity(c.PostForm("quantity"), true)
	var err error
	if ok {
		err = a.DB.Tx(func(tx *sqlTx) error { return store.UpdateCart(tx, owner(c), id, qty) })
	} else {
		err = store.FieldError(store.WholeMessage, key)
	}
	if err != nil {
		d, derr := a.cartData(c)
		if derr != nil {
			a.fail(c, derr)
			return
		}
		d["values"] = form{"product_id": c.PostForm("product_id"), "quantity": c.PostForm("quantity")}
		a.reject(c, http.StatusUnprocessableEntity, "cart", d, err)
		return
	}
	a.flash(c, "Cart updated.")
	c.Redirect(http.StatusSeeOther, "/cart")
}

func (a *App) cartRemove(c *gin.Context) {
	id, _ := strconv.ParseInt(c.PostForm("product_id"), 10, 64)
	if err := a.DB.Tx(func(tx *sqlTx) error { return store.RemoveFromCart(tx, owner(c), id) }); err != nil {
		a.fail(c, err)
		return
	}
	c.Redirect(http.StatusSeeOther, "/cart")
}

func (a *App) cartClear(c *gin.Context) {
	if err := a.DB.Tx(func(tx *sqlTx) error { return store.ClearCart(tx, owner(c)) }); err != nil {
		a.fail(c, err)
		return
	}
	a.flash(c, "Your cart is empty.")
	c.Redirect(http.StatusSeeOther, "/cart")
}

func (a *App) favorite(on bool) gin.HandlerFunc {
	return func(c *gin.Context) {
		id, _ := strconv.ParseInt(c.Param("id"), 10, 64)
		if err := a.DB.Tx(func(tx *sqlTx) error { return store.SetFavorite(tx, userOf(c).ID, id, on) }); err != nil {
			a.fail(c, err)
			return
		}
		c.Redirect(http.StatusSeeOther, localPath(c.PostForm("next"), "/favorites"))
	}
}

func (a *App) favoritesData(c *gin.Context) (gin.H, error) {
	d := a.view(c)
	products, err := store.Favorites(a.DB, userOf(c).ID)
	d["products"], d["favorites"] = products, a.favoriteIDs(c)
	return d, err
}

func (a *App) favorites(c *gin.Context) {
	d, err := a.favoritesData(c)
	if err != nil {
		a.fail(c, err)
		return
	}
	a.render(c, http.StatusOK, "favorites", d)
}
