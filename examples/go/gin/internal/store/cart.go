package store

import (
	"fmt"

	"ginstorefront/internal/models"
)

func UserOwner(id int64) string      { return fmt.Sprintf("u:%d", id) }
func GuestOwner(token string) string { return "g:" + token }

func qtyKey(productID int64) string { return fmt.Sprintf("qty-%d", productID) }

// AddToCart checks members-only access and stock against what the cart already holds.
func AddToCart(q Querier, owner string, user *models.User, productID, quantity int64) error {
	key := qtyKey(productID)
	p, err := ProductByID(q, productID)
	if err != nil {
		return err
	}
	if p == nil {
		return FieldError("That product does not exist.", key)
	}
	if p.MembersOnly && !user.IsMember() {
		return FieldError("That product is for members only.", key)
	}
	var held int64
	_ = q.QueryRow("SELECT quantity FROM cart_items WHERE owner = ? AND product_id = ?", owner, productID).Scan(&held)
	if held+quantity > p.Stock {
		return FieldError(fmt.Sprintf("Only %d in stock.", p.Stock), key)
	}
	if held+quantity > 99 {
		return FieldError(QuantityMessage, key)
	}
	_, err = q.Exec(`INSERT INTO cart_items (owner, product_id, quantity) VALUES (?, ?, ?)
		ON CONFLICT (owner, product_id) DO UPDATE SET quantity = quantity + excluded.quantity`, owner, productID, quantity)
	return internal(err)
}

// UpdateCart sets a quantity; zero removes the line.
func UpdateCart(q Querier, owner string, productID, quantity int64) error {
	if quantity == 0 {
		return RemoveFromCart(q, owner, productID)
	}
	p, err := ProductByID(q, productID)
	if err != nil {
		return err
	}
	if p == nil {
		return FieldError("That product does not exist.", qtyKey(productID))
	}
	if quantity > p.Stock {
		return FieldError(fmt.Sprintf("Only %d in stock.", p.Stock), qtyKey(productID))
	}
	_, err = q.Exec("UPDATE cart_items SET quantity = ? WHERE owner = ? AND product_id = ?", quantity, owner, productID)
	return internal(err)
}

func RemoveFromCart(q Querier, owner string, productID int64) error {
	_, err := q.Exec("DELETE FROM cart_items WHERE owner = ? AND product_id = ?", owner, productID)
	return internal(err)
}

func ClearCart(q Querier, owner string) error {
	_, err := q.Exec("DELETE FROM cart_items WHERE owner = ?", owner)
	return internal(err)
}

func CartLines(q Querier, owner string) ([]models.CartLine, error) {
	rows, err := q.Query(`SELECT p.id, p.slug, p.name, p.price_cents, c.quantity FROM cart_items c JOIN products p ON p.id = c.product_id
		WHERE c.owner = ? ORDER BY p.id`, owner)
	if err != nil {
		return nil, internal(err)
	}
	defer rows.Close()
	var out []models.CartLine
	for rows.Next() {
		var l models.CartLine
		if err := rows.Scan(&l.ProductID, &l.Slug, &l.Name, &l.UnitPrice, &l.Quantity); err != nil {
			return nil, internal(err)
		}
		l.Total = l.UnitPrice * models.Money(l.Quantity)
		out = append(out, l)
	}
	return out, internal(rows.Err())
}

func CartCount(q Querier, owner string) int64 {
	var n int64
	_ = q.QueryRow("SELECT COALESCE(SUM(quantity), 0) FROM cart_items WHERE owner = ?", owner).Scan(&n)
	return n
}

// MergeGuestCart moves the guest cart into the account cart, capped at stock, and then reconciles the whole account cart:
// sold-out lines are removed and over-stock lines are capped.
func MergeGuestCart(q Querier, guest string, user *models.User) error {
	owner := UserOwner(user.ID)
	if _, err := q.Exec(`INSERT INTO cart_items (owner, product_id, quantity)
		SELECT ?, product_id, quantity FROM cart_items WHERE owner = ? ON CONFLICT (owner, product_id) DO UPDATE SET quantity = MIN(99, quantity + excluded.quantity)`, owner, guest); err != nil {
		return internal(err)
	}
	if err := ClearCart(q, guest); err != nil {
		return err
	}
	if !user.IsMember() {
		if _, err := q.Exec("DELETE FROM cart_items WHERE owner = ? AND product_id IN (SELECT id FROM products WHERE members_only = 1)", owner); err != nil {
			return internal(err)
		}
	}
	if _, err := q.Exec("DELETE FROM cart_items WHERE owner = ? AND product_id IN (SELECT id FROM products WHERE stock = 0)", owner); err != nil {
		return internal(err)
	}
	_, err := q.Exec(`UPDATE cart_items SET quantity = (SELECT stock FROM products WHERE id = product_id)
		WHERE owner = ? AND quantity > (SELECT stock FROM products WHERE id = product_id)`, owner)
	return internal(err)
}
