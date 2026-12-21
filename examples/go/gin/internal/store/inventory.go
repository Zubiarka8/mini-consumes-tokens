package store

import "fmt"

// Adjust is the only writer of products.stock: the update refuses to go below zero and records a movement.
func Adjust(q Querier, productID, delta int64, reason, reference string) error {
	res, err := q.Exec("UPDATE products SET stock = stock + ? WHERE id = ? AND stock + ? >= 0", delta, productID, delta)
	if err != nil {
		return internal(err)
	}
	if n, _ := res.RowsAffected(); n == 0 {
		return Reject("Not enough stock.")
	}
	_, err = q.Exec("INSERT INTO stock_movements (product_id, delta, reason, reference) VALUES (?, ?, ?, ?)", productID, delta, reason, reference)
	return internal(err)
}

func Restock(q Querier, productID int64, quantity string) error {
	n, ok := ParseWhole(quantity, 1, 100000)
	if !ok {
		return FieldError("Enter a whole number from 1 to 100000.", "restock-"+fmt.Sprint(productID))
	}
	if p, err := ProductByID(q, productID); err != nil || p == nil {
		return Reject("That product does not exist.")
	}
	return Adjust(q, productID, n, "restock", "admin")
}

func SetPrice(q Querier, productID int64, price string) error {
	cents, ok := ParsePrice(price)
	if !ok {
		return FieldError(PriceMessage, "price-"+fmt.Sprint(productID))
	}
	_, err := q.Exec("UPDATE products SET price_cents = ? WHERE id = ?", cents, productID)
	return internal(err)
}
