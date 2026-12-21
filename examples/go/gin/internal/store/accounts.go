package store

import (
	"database/sql"
	"errors"
	"strings"

	"ginstorefront/internal/models"
)

func isNoRows(err error) bool { return errors.Is(err, sql.ErrNoRows) }

const userSelect = `SELECT u.id, u.email, u.name, u.role, p.id, p.code, p.name, p.monthly_fee_cents, p.discount_percent, p.free_shipping
	FROM users u LEFT JOIN plans p ON p.id = u.plan_id `

func scanUser(row *sql.Row) (*models.User, error) {
	var u models.User
	var pid sql.NullInt64
	var code, pname sql.NullString
	var fee, disc, free sql.NullInt64
	err := row.Scan(&u.ID, &u.Email, &u.Name, &u.Role, &pid, &code, &pname, &fee, &disc, &free)
	if isNoRows(err) {
		return nil, nil
	}
	if err != nil {
		return nil, internal(err)
	}
	if pid.Valid {
		u.Plan = &models.Plan{ID: pid.Int64, Code: code.String, Name: pname.String, MonthlyFee: models.Money(fee.Int64), DiscountPercent: disc.Int64, FreeShipping: free.Int64 == 1}
	}
	return &u, nil
}

func FindUser(q Querier, id int64) (*models.User, error) {
	return scanUser(q.QueryRow(userSelect+"WHERE u.id = ?", id))
}

func FindByEmail(q Querier, email string) (*models.User, error) {
	return scanUser(q.QueryRow(userSelect+"WHERE u.email = ?", email))
}

// Register validates the sign-up fields and inserts the account; it returns the first field at fault in the error.
func Register(q Querier, name, email, password, role string) (*models.User, error) {
	if m := Required(name, "your name"); m != "" {
		return nil, FieldError(m, "name")
	}
	if m := EmailRule(email); m != "" {
		return nil, FieldError(m, "email")
	}
	if m := PasswordRuleCheck(password); m != "" {
		return nil, FieldError(m, "password")
	}
	if u, err := FindByEmail(q, email); err != nil {
		return nil, err
	} else if u != nil {
		return nil, FieldError("An account with that email already exists.", "email")
	}
	res, err := q.Exec("INSERT INTO users (email, name, password_hash, role) VALUES (?, ?, ?, ?)", email, strings.TrimSpace(name), HashPassword(password), role)
	if err != nil {
		return nil, internal(err)
	}
	id, _ := res.LastInsertId()
	return FindUser(q, id)
}

// Authenticate returns one generic rejection for an unknown email and for a wrong password.
func Authenticate(q Querier, email, password string) (*models.User, error) {
	var id int64
	var hash string
	err := q.QueryRow("SELECT id, password_hash FROM users WHERE email = ?", email).Scan(&id, &hash)
	if isNoRows(err) {
		VerifyPassword(password, "00:00") // keep the timing close to a real check
		return nil, Reject(LoginFailed)
	}
	if err != nil {
		return nil, internal(err)
	}
	if !VerifyPassword(password, hash) {
		return nil, Reject(LoginFailed)
	}
	return FindUser(q, id)
}

// ResetUser sets the role, password and plan of a seeded account.
func ResetUser(q Querier, id int64, role, password, plan string) error {
	var planID any
	if plan != "" {
		var pid int64
		if err := q.QueryRow("SELECT id FROM plans WHERE code = ?", plan).Scan(&pid); err != nil {
			return internal(err)
		}
		planID = pid
	}
	_, err := q.Exec("UPDATE users SET role = ?, password_hash = ?, plan_id = ? WHERE id = ?", role, HashPassword(password), planID, id)
	return internal(err)
}

// ChangePassword checks the current password, the digit policy and the confirmation, then ends the other sessions.
func ChangePassword(q Querier, userID int64, keepToken, current, next, confirm string) error {
	var hash string
	if err := q.QueryRow("SELECT password_hash FROM users WHERE id = ?", userID).Scan(&hash); err != nil {
		return internal(err)
	}
	if current == "" {
		return FieldError("Enter your current password.", "current_password")
	}
	if !VerifyPassword(current, hash) {
		return FieldError("Your current password is incorrect.", "current_password")
	}
	if m := PasswordRuleCheck(next); m != "" {
		return FieldError(m, "new_password")
	}
	if next != confirm {
		return FieldError("The two passwords do not match.", "confirm_password")
	}
	if _, err := q.Exec("UPDATE users SET password_hash = ? WHERE id = ?", HashPassword(next), userID); err != nil {
		return internal(err)
	}
	_, err := q.Exec("DELETE FROM sessions WHERE user_id = ? AND token <> ?", userID, keepToken)
	return internal(err)
}

func Addresses(q Querier, userID int64) ([]models.Address, error) {
	rows, err := q.Query("SELECT id, line1, city, postal_code, is_default FROM addresses WHERE user_id = ? ORDER BY id", userID)
	if err != nil {
		return nil, internal(err)
	}
	defer rows.Close()
	var out []models.Address
	for rows.Next() {
		var a models.Address
		if err := rows.Scan(&a.ID, &a.Line1, &a.City, &a.PostalCode, &a.IsDefault); err != nil {
			return nil, internal(err)
		}
		out = append(out, a)
	}
	return out, internal(rows.Err())
}

// AddAddress validates the fields; the first address of a user becomes the default.
func AddAddress(q Querier, userID int64, line1, city, postal string) error {
	for _, f := range [][3]string{{line1, "a street address", "line1"}, {city, "a city", "city"}, {postal, "a postal code", "postal_code"}} {
		if m := Required(f[0], f[1]); m != "" {
			return FieldError(m, f[2])
		}
	}
	var n int
	if err := q.QueryRow("SELECT COUNT(*) FROM addresses WHERE user_id = ?", userID).Scan(&n); err != nil {
		return internal(err)
	}
	_, err := q.Exec("INSERT INTO addresses (user_id, line1, city, postal_code, is_default) VALUES (?, ?, ?, ?, ?)", userID, strings.TrimSpace(line1), strings.TrimSpace(city), strings.TrimSpace(postal), n == 0)
	return internal(err)
}

// SetDefaultAddress keeps exactly one default: the old one is cleared before the new one is set.
func SetDefaultAddress(q Querier, userID, addressID int64) error {
	var owner int64
	if err := q.QueryRow("SELECT user_id FROM addresses WHERE id = ?", addressID).Scan(&owner); err != nil || owner != userID {
		return Reject("That address does not exist.")
	}
	if _, err := q.Exec("UPDATE addresses SET is_default = 0 WHERE user_id = ?", userID); err != nil {
		return internal(err)
	}
	_, err := q.Exec("UPDATE addresses SET is_default = 1 WHERE id = ?", addressID)
	return internal(err)
}

func UpdateName(q Querier, userID int64, name string) error {
	if m := Required(name, "your name"); m != "" {
		return FieldError(m, "name")
	}
	_, err := q.Exec("UPDATE users SET name = ? WHERE id = ?", strings.TrimSpace(name), userID)
	return internal(err)
}

func Plans(q Querier) ([]models.Plan, error) {
	rows, err := q.Query("SELECT id, code, name, monthly_fee_cents, discount_percent, free_shipping FROM plans ORDER BY monthly_fee_cents")
	if err != nil {
		return nil, internal(err)
	}
	defer rows.Close()
	var out []models.Plan
	for rows.Next() {
		var p models.Plan
		if err := rows.Scan(&p.ID, &p.Code, &p.Name, &p.MonthlyFee, &p.DiscountPercent, &p.FreeShipping); err != nil {
			return nil, internal(err)
		}
		out = append(out, p)
	}
	return out, internal(rows.Err())
}

// JoinPlan charges the simulated card first; a decline changes nothing.
func JoinPlan(q Querier, userID int64, code, card string) error {
	if m := CardRule(card); m != "" {
		return FieldError(m, "card")
	}
	if err := Charge(card); err != nil {
		return err
	}
	var pid int64
	if err := q.QueryRow("SELECT id FROM plans WHERE code = ?", code).Scan(&pid); err != nil {
		return Reject("That plan does not exist.")
	}
	_, err := q.Exec("UPDATE users SET plan_id = ? WHERE id = ?", pid, userID)
	return internal(err)
}

// Charge simulates the payment provider: the 0002 test card is declined.
func Charge(card string) error {
	if strings.HasSuffix(strings.ReplaceAll(card, " ", ""), "0002") {
		return FieldError("Your card was declined.", "card")
	}
	return nil
}
