package store

import (
	"fmt"

	"ginstorefront/internal/models"
)

// RequestReturn validates each line quantity, the delivery state and the window of the policy version stored on the
// order. The refund is pro rata to the discounts, minus the restocking fee, and never above what was paid.
func RequestReturn(q Querier, orderID int64, quantities map[int64]string) (int64, error) {
	o, err := FindOrder(q, orderID)
	if err != nil {
		return 0, err
	}
	if o == nil {
		return 0, Reject("That order does not exist.")
	}
	if o.Status != models.StatusDelivered {
		return 0, Reject("Only delivered orders can be returned.")
	}
	var window, fee int64
	var open int
	if err := q.QueryRow("SELECT window_days, restocking_fee_percent FROM return_policies WHERE version = ?", o.PolicyVersion).Scan(&window, &fee); err != nil {
		return 0, internal(err)
	}
	if err := q.QueryRow("SELECT julianday('now') <= julianday(?) + ?", o.DeliveredAt, window).Scan(&open); err != nil {
		return 0, internal(err)
	}
	if open == 0 {
		return 0, Reject(fmt.Sprintf("The %d-day return window for this order has closed.", window))
	}
	var goods models.Money
	picked := map[int64]int64{}
	for _, l := range o.Lines {
		key := fmt.Sprintf("return-%d", l.ID)
		n, ok := ParseQuantity(quantities[l.ID], true)
		if !ok && quantities[l.ID] != "" {
			return 0, FieldError("Enter a whole number.", key)
		}
		if n > l.Quantity-l.Returned {
			return 0, FieldError(fmt.Sprintf("You can return at most %d.", l.Quantity-l.Returned), key)
		}
		if n > 0 {
			picked[l.ID] = n
			goods += l.UnitPrice * models.Money(n)
		}
	}
	if len(picked) == 0 {
		return 0, FieldError("Choose at least one item to return.", fmt.Sprintf("return-%d", o.Lines[0].ID))
	}
	paid := goods * (o.Subtotal - o.Discount) / o.Subtotal
	refund := paid - paid*models.Money(fee)/100
	res, err := q.Exec("INSERT INTO return_requests (order_id, status, refund_cents) VALUES (?, ?, ?)", orderID, models.StatusRequested, refund)
	if err != nil {
		return 0, internal(err)
	}
	id, _ := res.LastInsertId()
	for lineID, n := range picked {
		if _, err := q.Exec("INSERT INTO return_lines (return_request_id, order_line_id, quantity) VALUES (?, ?, ?)", id, lineID, n); err != nil {
			return 0, internal(err)
		}
		if _, err := q.Exec("UPDATE order_lines SET returned_quantity = returned_quantity + ? WHERE id = ?", n, lineID); err != nil {
			return 0, internal(err)
		}
	}
	return id, nil
}

type returnLine struct{ productID, lineID, qty int64 }

func requestLines(q Querier, requestID int64) ([]returnLine, error) {
	rows, err := q.Query("SELECT l.product_id, l.id, r.quantity FROM return_lines r JOIN order_lines l ON l.id = r.order_line_id WHERE r.return_request_id = ? ORDER BY l.product_id", requestID)
	if err != nil {
		return nil, internal(err)
	}
	defer rows.Close()
	var out []returnLine
	for rows.Next() {
		var l returnLine
		if err := rows.Scan(&l.productID, &l.lineID, &l.qty); err != nil {
			return nil, internal(err)
		}
		out = append(out, l)
	}
	return out, internal(rows.Err())
}

// DecideReturn approves (refund, restock) or rejects (frees the reserved quantities) a requested return.
func DecideReturn(q Querier, requestID int64, approve bool) error {
	var orderID int64
	var status string
	var refund models.Money
	if err := q.QueryRow("SELECT order_id, status, refund_cents FROM return_requests WHERE id = ?", requestID).Scan(&orderID, &status, &refund); err != nil {
		return Reject("That return request does not exist.")
	}
	if status != models.StatusRequested {
		return Reject("That return was already decided.")
	}
	lines, err := requestLines(q, requestID)
	if err != nil {
		return err
	}
	if !approve {
		for _, l := range lines {
			if _, err := q.Exec("UPDATE order_lines SET returned_quantity = returned_quantity - ? WHERE id = ?", l.qty, l.lineID); err != nil {
				return internal(err)
			}
		}
		_, err := q.Exec("UPDATE return_requests SET status = ? WHERE id = ?", models.StatusRejected, requestID)
		return internal(err)
	}
	var total, refunded models.Money
	if err := q.QueryRow("SELECT total_cents, refunded_cents FROM orders WHERE id = ?", orderID).Scan(&total, &refunded); err != nil {
		return internal(err)
	}
	refund = min(refund, total-refunded)
	if _, err := q.Exec("UPDATE orders SET refunded_cents = refunded_cents + ? WHERE id = ?", refund, orderID); err != nil {
		return internal(err)
	}
	if _, err := q.Exec("UPDATE return_requests SET status = ?, refund_cents = ? WHERE id = ?", models.StatusApproved, refund, requestID); err != nil {
		return internal(err)
	}
	for _, l := range lines {
		if err := Adjust(q, l.productID, l.qty, "return", fmt.Sprintf("order %d", orderID)); err != nil {
			return err
		}
	}
	return nil
}

func ReturnRequests(q Querier, orderID int64, pendingOnly bool) ([]models.ReturnRequest, error) {
	query, args := "SELECT id, order_id, status, refund_cents FROM return_requests", []any{}
	switch {
	case orderID != 0:
		query, args = query+" WHERE order_id = ?", append(args, orderID)
	case pendingOnly:
		query, args = query+" WHERE status = ?", append(args, models.StatusRequested)
	}
	rows, err := q.Query(query+" ORDER BY id", args...)
	if err != nil {
		return nil, internal(err)
	}
	defer rows.Close()
	var out []models.ReturnRequest
	for rows.Next() {
		var r models.ReturnRequest
		if err := rows.Scan(&r.ID, &r.OrderID, &r.Status, &r.Refund); err != nil {
			return nil, internal(err)
		}
		out = append(out, r)
	}
	return out, internal(rows.Err())
}
