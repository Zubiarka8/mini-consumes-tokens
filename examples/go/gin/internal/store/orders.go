package store

import (
	"fmt"
	"strings"

	"ginstorefront/internal/models"
)

const orderSelect = `SELECT id, user_id, status, subtotal_cents, discount_cents, shipping_cents, total_cents, refunded_cents, policy_version,
	COALESCE(delivered_at, ''), COALESCE(tracking_number, ''), created_at FROM orders `

func scanOrder(r scanner) (*models.Order, error) {
	var o models.Order
	err := r.Scan(&o.ID, &o.UserID, &o.Status, &o.Subtotal, &o.Discount, &o.Shipping, &o.Total, &o.Refunded, &o.PolicyVersion, &o.DeliveredAt, &o.Tracking, &o.CreatedAt)
	return &o, err
}

func recordEvent(q Querier, orderID int64, status, note string) error {
	_, err := q.Exec("INSERT INTO tracking_events (order_id, status, note) VALUES (?, ?, ?)", orderID, status, note)
	return internal(err)
}

// FindOrder loads an order with its lines and tracking events.
func FindOrder(q Querier, id int64) (*models.Order, error) {
	o, err := scanOrder(q.QueryRow(orderSelect+"WHERE id = ?", id))
	if isNoRows(err) {
		return nil, nil
	}
	if err != nil {
		return nil, internal(err)
	}
	return o, loadOrderParts(q, o)
}

func loadOrderParts(q Querier, o *models.Order) error {
	rows, err := q.Query("SELECT id, product_id, product_name, unit_price_cents, quantity, returned_quantity FROM order_lines WHERE order_id = ? ORDER BY product_id", o.ID)
	if err != nil {
		return internal(err)
	}
	for rows.Next() {
		var l models.OrderLine
		if err := rows.Scan(&l.ID, &l.ProductID, &l.Name, &l.UnitPrice, &l.Quantity, &l.Returned); err != nil {
			rows.Close()
			return internal(err)
		}
		o.Lines = append(o.Lines, l)
	}
	rows.Close()
	ev, err := q.Query("SELECT status, note, occurred_at FROM tracking_events WHERE order_id = ? ORDER BY id", o.ID)
	if err != nil {
		return internal(err)
	}
	defer ev.Close()
	for ev.Next() {
		var e models.Event
		if err := ev.Scan(&e.Status, &e.Note, &e.At); err != nil {
			return internal(err)
		}
		o.Events = append(o.Events, e)
	}
	return internal(ev.Err())
}

func listOrders(q Querier, where string, args ...any) ([]*models.Order, error) {
	rows, err := q.Query(orderSelect+where+" ORDER BY id DESC", args...)
	if err != nil {
		return nil, internal(err)
	}
	var out []*models.Order
	for rows.Next() {
		o, err := scanOrder(rows)
		if err != nil {
			rows.Close()
			return nil, internal(err)
		}
		out = append(out, o)
	}
	rows.Close()
	for _, o := range out {
		if err := loadOrderParts(q, o); err != nil {
			return nil, err
		}
	}
	return out, nil
}

func OrdersForUser(q Querier, userID int64) ([]*models.Order, error) {
	return listOrders(q, "WHERE user_id = ?", userID)
}

// SearchOrders filters by order number or customer email and by status, for the admin list.
func SearchOrders(q Querier, text, state string) ([]*models.Order, error) {
	where, args := []string{"1 = 1"}, []any{}
	if t := strings.TrimSpace(text); t != "" {
		where = append(where, "(CAST(id AS TEXT) = ? OR user_id IN (SELECT id FROM users WHERE email LIKE ?))")
		args = append(args, t, "%"+t+"%")
	}
	if state != "" {
		where = append(where, "status = ?")
		args = append(args, state)
	}
	return listOrders(q, "WHERE "+strings.Join(where, " AND "), args...)
}

// CancelOrder is allowed only before dispatch; it releases stock in product order and refunds in full.
func CancelOrder(q Querier, orderID int64) error {
	o, err := FindOrder(q, orderID)
	if err != nil {
		return err
	}
	if o == nil {
		return Reject("That order does not exist.")
	}
	if o.Status != models.StatusPending && o.Status != models.StatusPacked {
		return Reject("Only orders that have not shipped can be cancelled.")
	}
	for _, l := range o.Lines {
		if err := Adjust(q, l.ProductID, l.Quantity, "cancellation", fmt.Sprintf("order %d", orderID)); err != nil {
			return err
		}
	}
	if _, err := q.Exec("UPDATE orders SET status = ?, refunded_cents = total_cents WHERE id = ?", models.StatusCancelled, orderID); err != nil {
		return internal(err)
	}
	return recordEvent(q, orderID, models.StatusCancelled, "Order cancelled and refunded in full")
}

var nextStatus = map[string]string{
	models.StatusPending:   models.StatusPacked,
	models.StatusPacked:    models.StatusInTransit,
	models.StatusInTransit: models.StatusDelivered,
}

// AdvanceOrder moves pending -> packed -> in transit -> delivered; any other move is rejected.
func AdvanceOrder(q Querier, orderID int64) (string, error) {
	o, err := FindOrder(q, orderID)
	if err != nil {
		return "", err
	}
	if o == nil {
		return "", Reject("That order does not exist.")
	}
	next, ok := nextStatus[o.Status]
	if !ok {
		return "", Reject(fmt.Sprintf("A %s order cannot move on.", strings.ToLower(o.Status)))
	}
	if _, err := q.Exec("UPDATE orders SET status = ? WHERE id = ?", next, orderID); err != nil {
		return "", internal(err)
	}
	if next == models.StatusInTransit {
		if _, err := q.Exec("UPDATE orders SET tracking_number = printf('TRK-%06d', id) WHERE id = ?", orderID); err != nil {
			return "", internal(err)
		}
	}
	if next == models.StatusDelivered {
		if _, err := q.Exec("UPDATE orders SET delivered_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?", orderID); err != nil {
			return "", internal(err)
		}
	}
	return next, recordEvent(q, orderID, next, "Order is now: "+next)
}
