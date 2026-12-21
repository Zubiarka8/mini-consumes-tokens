package web

import (
	"net/http"
	"net/url"

	"github.com/gin-gonic/gin"

	"ginstorefront/internal/store"
)

func (a *App) loginForm(c *gin.Context) {
	d := a.view(c)
	d["next"] = c.Query("next")
	a.render(c, http.StatusOK, "login", d)
}

// startSession replaces the guest session with a signed-in one and merges the guest cart in the same transaction.
func (a *App) startSession(c *gin.Context, user *store.User) error {
	old := sess(c).Token
	var fresh *store.Session
	err := a.DB.Tx(func(tx *sqlTx) error {
		var err error
		if fresh, err = store.NewSession(tx); err != nil {
			return err
		}
		if _, err = tx.Exec("UPDATE sessions SET user_id = ? WHERE token = ?", user.ID, fresh.Token); err != nil {
			return err
		}
		if err = store.MergeGuestCart(tx, store.GuestOwner(old), user); err != nil {
			return err
		}
		return store.DeleteSession(tx, old)
	})
	if err == nil {
		a.setCookie(c, fresh.Token)
		_ = store.SetFlash(a.DB, fresh.Token, "Welcome, "+user.Name+".")
	}
	return err
}

func (a *App) login(c *gin.Context) {
	email, password := c.PostForm("email"), c.PostForm("password")
	d := a.view(c)
	d["values"], d["next"] = formValues(c, "email"), c.PostForm("next")
	errs := d["errors"].(map[string]string)
	if m := store.EmailRule(email); m != "" {
		errs["email"] = m
	}
	if password == "" {
		errs["password"] = "Enter your password."
	}
	if len(errs) > 0 {
		a.render(c, http.StatusUnprocessableEntity, "login", d)
		return
	}
	user, err := store.Authenticate(a.DB, email, password)
	if err == nil {
		if err = a.startSession(c, user); err == nil {
			c.Redirect(http.StatusSeeOther, localPath(c.PostForm("next"), "/"))
			return
		}
	}
	if _, field := fieldOf(err); field == "" {
		if msg, _ := fieldOf(err); msg == store.LoginFailed {
			// One generic message and status for an unknown account and a wrong password; the password field is not echoed.
			a.reject(c, http.StatusUnauthorized, "login", d, err)
			return
		}
	}
	a.fail(c, err)
}

func (a *App) registerForm(c *gin.Context) { a.render(c, http.StatusOK, "register", a.view(c)) }

func (a *App) register(c *gin.Context) {
	d := a.view(c)
	d["values"] = formValues(c, "name", "email")
	errs := d["errors"].(map[string]string)
	name, email, password := c.PostForm("name"), c.PostForm("email"), c.PostForm("password")
	if m := store.Required(name, "your name"); m != "" {
		errs["name"] = m
	}
	if m := store.EmailRule(email); m != "" {
		errs["email"] = m
	}
	if m := store.PasswordRuleCheck(password); m != "" {
		errs["password"] = m
	} else if password != c.PostForm("confirm_password") {
		errs["confirm_password"] = "The two passwords do not match."
	}
	if len(errs) > 0 {
		a.render(c, http.StatusUnprocessableEntity, "register", d)
		return
	}
	var user *store.User
	err := a.DB.Tx(func(tx *sqlTx) error {
		var err error
		user, err = store.Register(tx, name, email, password, store.RoleCustomer)
		return err
	})
	if err == nil {
		err = a.startSession(c, user)
	}
	if err != nil {
		a.reject(c, http.StatusUnprocessableEntity, "register", d, err)
		return
	}
	c.Redirect(http.StatusSeeOther, "/")
}

func (a *App) logout(c *gin.Context) {
	_ = store.DeleteSession(a.DB, sess(c).Token)
	a.setCookie(c, "")
	c.Redirect(http.StatusSeeOther, "/")
}

func (a *App) profileData(c *gin.Context) (gin.H, error) {
	d := a.view(c)
	addrs, err := store.Addresses(a.DB, userOf(c).ID)
	d["addresses"] = addrs
	return d, err
}

func (a *App) profile(c *gin.Context) {
	d, err := a.profileData(c)
	if err != nil {
		a.fail(c, err)
		return
	}
	a.render(c, http.StatusOK, "profile", d)
}

// profileAction runs one profile form: success redirects with a flash, a rejection re-renders with the kept input.
func (a *App) profileAction(c *gin.Context, ok string, keep []string, run func(tx *sqlTx) error) {
	err := a.DB.Tx(run)
	if err == nil {
		a.flash(c, ok)
		c.Redirect(http.StatusSeeOther, "/profile")
		return
	}
	d, derr := a.profileData(c)
	if derr != nil {
		a.fail(c, derr)
		return
	}
	d["values"] = formValues(c, keep...)
	a.reject(c, http.StatusUnprocessableEntity, "profile", d, err)
}

func (a *App) profileName(c *gin.Context) {
	a.profileAction(c, "Profile saved.", []string{"name"}, func(tx *sqlTx) error {
		return store.UpdateName(tx, userOf(c).ID, c.PostForm("name"))
	})
}

func (a *App) password(c *gin.Context) {
	a.profileAction(c, "Password changed. Other sessions were signed out.", nil, func(tx *sqlTx) error {
		return store.ChangePassword(tx, userOf(c).ID, sess(c).Token, c.PostForm("current_password"), c.PostForm("new_password"), c.PostForm("confirm_password"))
	})
}

func (a *App) address(c *gin.Context) {
	a.profileAction(c, "Address added.", []string{"line1", "city", "postal_code"}, func(tx *sqlTx) error {
		return store.AddAddress(tx, userOf(c).ID, c.PostForm("line1"), c.PostForm("city"), c.PostForm("postal_code"))
	})
}

func (a *App) membershipData(c *gin.Context) (gin.H, error) {
	d := a.view(c)
	plans, err := store.Plans(a.DB)
	d["plans"] = plans
	return d, err
}

func (a *App) membership(c *gin.Context) {
	d, err := a.membershipData(c)
	if err != nil {
		a.fail(c, err)
		return
	}
	a.render(c, http.StatusOK, "membership", d)
}

func (a *App) join(c *gin.Context) {
	err := a.DB.Tx(func(tx *sqlTx) error {
		return store.JoinPlan(tx, userOf(c).ID, c.PostForm("plan"), c.PostForm("card"))
	})
	if err == nil {
		a.flash(c, "Welcome to the "+url.QueryEscape(c.PostForm("plan"))+" plan.")
		c.Redirect(http.StatusSeeOther, "/membership")
		return
	}
	d, derr := a.membershipData(c)
	if derr != nil {
		a.fail(c, derr)
		return
	}
	d["values"] = formValues(c, "plan")
	a.reject(c, http.StatusUnprocessableEntity, "membership", d, err)
}
