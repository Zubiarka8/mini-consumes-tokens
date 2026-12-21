// Package web is the Gin layer: routes, session and CSRF middleware, role checks and template rendering.
package web

import (
	"embed"
	"errors"
	"html/template"
	"net/http"
	"net/url"
	"strconv"
	"strings"

	"github.com/gin-gonic/gin"

	"ginstorefront/internal/store"
)

//go:embed templates/*.html
var templateFS embed.FS

const cookieName = "sid"

type App struct {
	DB    *store.DB
	pages map[string]*template.Template
}

type form map[string]string

var pageNames = []string{"catalog", "product", "cart", "checkout", "login", "register", "profile", "membership", "orders", "order",
	"favorites", "admin-orders", "admin-products", "admin-returns", "admin-promotions", "error"}

func dict(kv ...any) map[string]any {
	m := map[string]any{}
	for i := 0; i+1 < len(kv); i += 2 {
		m[kv[i].(string)] = kv[i+1]
	}
	return m
}

// New builds the router. staticDir is served at /, one folder per asset kind.
func New(db *store.DB, staticDir string) (*gin.Engine, error) {
	a := &App{DB: db, pages: map[string]*template.Template{}}
	funcs := template.FuncMap{"dict": dict, "item": item, "sub": func(a, b int64) int64 { return a - b }, "str": itoa}
	for _, name := range pageNames {
		t, err := template.New(name).Funcs(funcs).ParseFS(templateFS, "templates/layout.html", "templates/parts.html", "templates/"+name+".html")
		if err != nil {
			return nil, err
		}
		a.pages[name] = t
	}
	gin.SetMode(gin.ReleaseMode)
	r := gin.New()
	r.Use(gin.Recovery(), a.session)
	for _, dir := range []string{"css", "js", "img", "vendor"} {
		r.Static("/"+dir, staticDir+"/"+dir)
	}
	r.NoRoute(func(c *gin.Context) { a.errorPage(c, http.StatusNotFound, "Page not found.") })

	r.GET("/", a.catalog)
	r.GET("/products/:slug", a.product)
	r.GET("/cart", a.cart)
	r.POST("/cart/add", a.csrf, a.cartAdd)
	r.POST("/cart/update", a.csrf, a.cartUpdate)
	r.POST("/cart/remove", a.csrf, a.cartRemove)
	r.POST("/cart/clear", a.csrf, a.cartClear)
	r.GET("/login", a.loginForm)
	r.POST("/login", a.csrf, a.login)
	r.GET("/register", a.registerForm)
	r.POST("/register", a.csrf, a.register)
	r.POST("/logout", a.csrf, a.logout)
	r.GET("/membership", a.membership)

	in := r.Group("/", a.requireLogin)
	in.POST("/favorites/:id", a.csrf, a.favorite(true))
	in.POST("/favorites/:id/remove", a.csrf, a.favorite(false))
	in.GET("/favorites", a.favorites)
	in.POST("/membership", a.csrf, a.join)
	in.GET("/profile", a.profile)
	in.POST("/profile", a.csrf, a.profileName)
	in.POST("/profile/password", a.csrf, a.password)
	in.POST("/profile/address", a.csrf, a.address)
	in.GET("/checkout", a.checkoutForm)
	in.POST("/checkout", a.csrf, a.checkout)
	in.GET("/orders", a.orders)
	in.GET("/orders/:id", a.order)
	in.POST("/orders/:id/cancel", a.csrf, a.cancel)
	in.POST("/orders/:id/return", a.csrf, a.returnItems)

	staff := r.Group("/admin", a.requireLogin, a.requireRole(store.RoleSupport, store.RoleManager))
	staff.GET("/orders", a.adminOrders)
	staff.POST("/orders/:id/advance", a.csrf, a.advance)
	mgr := r.Group("/admin", a.requireLogin, a.requireRole(store.RoleManager))
	mgr.GET("/products", a.adminProducts)
	mgr.POST("/products/:id/restock", a.csrf, a.restock)
	mgr.POST("/products/:id/price", a.csrf, a.price)
	mgr.GET("/returns", a.adminReturns)
	mgr.POST("/returns/:id/approve", a.csrf, a.decide(true))
	mgr.POST("/returns/:id/reject", a.csrf, a.decide(false))
	mgr.GET("/promotions", a.adminPromotions)
	mgr.POST("/promotions/coupon", a.csrf, a.createCoupon)
	mgr.POST("/promotions/policy", a.csrf, a.createPolicy)
	return r, nil
}

func itoa(n int64) string { return strconv.FormatInt(n, 10) }

// session loads or starts the session behind the cookie and the signed-in user.
func (a *App) session(c *gin.Context) {
	var s *store.Session
	if token, err := c.Cookie(cookieName); err == nil {
		var lerr error
		if s, lerr = store.LoadSession(a.DB, token); lerr != nil {
			unavailable(c)
			return
		}
	}
	if s == nil {
		var err error
		if s, err = store.NewSession(a.DB); err != nil {
			unavailable(c)
			return
		}
		a.setCookie(c, s.Token)
	}
	c.Set("session", s)
	if s.UserID != 0 {
		u, err := store.FindUser(a.DB, s.UserID)
		if err != nil {
			unavailable(c)
			return
		}
		c.Set("user", u)
	}
	if s.Flash != "" {
		_ = store.SetFlash(a.DB, s.Token, "")
	}
	c.Next()
}

func (a *App) setCookie(c *gin.Context, token string) {
	http.SetCookie(c.Writer, &http.Cookie{Name: cookieName, Value: token, Path: "/", HttpOnly: true, SameSite: http.SameSiteLaxMode})
}

func sess(c *gin.Context) *store.Session { return c.MustGet("session").(*store.Session) }

func userOf(c *gin.Context) *store.User {
	u, _ := c.Get("user")
	user, _ := u.(*store.User)
	return user
}

func owner(c *gin.Context) string {
	if u := userOf(c); u != nil {
		return store.UserOwner(u.ID)
	}
	return store.GuestOwner(sess(c).Token)
}

// csrf rejects a post whose per-session form token is missing or stale.
func (a *App) csrf(c *gin.Context) {
	if c.PostForm("_csrf") != sess(c).CSRF {
		a.errorPage(c, http.StatusForbidden, "Your form expired. Go back, reload the page and try again.")
		return
	}
	c.Next()
}

func (a *App) requireLogin(c *gin.Context) {
	if userOf(c) == nil {
		c.Redirect(http.StatusSeeOther, "/login?next="+url.QueryEscape(c.Request.URL.RequestURI()))
		c.Abort()
		return
	}
	c.Next()
}

func (a *App) requireRole(roles ...string) gin.HandlerFunc {
	return func(c *gin.Context) {
		for _, r := range roles {
			if userOf(c).Role == r {
				c.Next()
				return
			}
		}
		a.errorPage(c, http.StatusForbidden, "You do not have access to that page.")
	}
}

// view returns the data every page shares.
func (a *App) view(c *gin.Context) gin.H {
	s := sess(c)
	cartCount := store.CartCount(a.DB, owner(c))
	return gin.H{"user": userOf(c), "csrf": s.CSRF, "flash": s.Flash, "cart_count": cartCount, "uri": c.Request.URL.RequestURI(),
		"errors": map[string]string{}, "values": form{}, "error": ""}
}

func (a *App) render(c *gin.Context, status int, page string, data gin.H) {
	c.Header("Content-Type", "text/html; charset=utf-8")
	c.Status(status)
	if err := a.pages[page].ExecuteTemplate(c.Writer, "layout", data); err != nil {
		_ = c.Error(err)
	}
}

func (a *App) errorPage(c *gin.Context, status int, msg string) {
	d := a.view(c)
	d["status"], d["message"] = status, msg
	a.render(c, status, "error", d)
	c.Abort()
}

// fail answers a database failure with 503 and anything else with 404 or 422 text; callers handle field errors first.
func (a *App) fail(c *gin.Context, err error) {
	var se *store.StoreError
	if errors.As(err, &se) && !se.Internal {
		a.errorPage(c, http.StatusUnprocessableEntity, se.Msg)
		return
	}
	a.errorPage(c, http.StatusServiceUnavailable, "The store is temporarily unavailable. Please try again.")
}

// reject renders page again with the error: a field error goes next to its input, any other rejection into the banner.
func (a *App) reject(c *gin.Context, status int, page string, d gin.H, err error) {
	var se *store.StoreError
	if !errors.As(err, &se) || se.Internal {
		a.errorPage(c, http.StatusServiceUnavailable, "The store is temporarily unavailable. Please try again.")
		return
	}
	if se.Field != "" {
		d["errors"].(map[string]string)[se.Field] = se.Msg
	} else {
		d["error"] = se.Msg
	}
	a.render(c, status, page, d)
}

// formValues keeps the non-sensitive input of a rejected form.
func formValues(c *gin.Context, names ...string) form {
	v := form{}
	for _, n := range names {
		v[n] = c.PostForm(n)
	}
	return v
}

func (a *App) flash(c *gin.Context, msg string) { _ = store.SetFlash(a.DB, sess(c).Token, msg) }

// localPath only lets a redirect target stay on this site.
func localPath(next, fallback string) string {
	if strings.HasPrefix(next, "/") && !strings.HasPrefix(next, "//") && !strings.Contains(next, "\\") {
		return next
	}
	return fallback
}

// unavailable answers before a session exists, so it cannot use the shared layout data.
func unavailable(c *gin.Context) {
	c.String(http.StatusServiceUnavailable, "The store is temporarily unavailable. Please try again.")
	c.Abort()
}

// item copies the page data and adds one item as .p, so a shared part sees both.
func item(d gin.H, p any) gin.H {
	out := gin.H{"p": p}
	for k, v := range d {
		out[k] = v
	}
	return out
}
