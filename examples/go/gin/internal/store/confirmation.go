package store

import (
	"fmt"
	"os"
	"path/filepath"
)

const queued = "awaiting delivery"

func confirmationBody(orderID int64, to string) string {
	return fmt.Sprintf("To: %s\nSubject: Order %d confirmed\n\nThank you for your order.\n", to, orderID)
}

// enqueueConfirmation runs in the purchase transaction, so the retry record commits with the order and rolls back with a decline.
func enqueueConfirmation(q Querier, orderID int64, to string) error {
	_, err := q.Exec("INSERT OR IGNORE INTO pending_confirmations (order_id, email, error) VALUES (?, ?, ?)", orderID, to, queued)
	return internal(err)
}

func clearConfirmation(q Querier, orderID int64) error {
	_, err := q.Exec("DELETE FROM pending_confirmations WHERE order_id = ?", orderID)
	return internal(err)
}

// publish makes order-<id>.txt hold exactly want: a temporary file in the same directory is synced and renamed over the
// final name, then the directory is synced. A missing, torn or foreign file is replaced, never trusted.
func publish(dir string, orderID int64, want string, syncDir func(string) error) error {
	if err := os.MkdirAll(dir, 0o755); err != nil {
		return err
	}
	tmp, err := os.CreateTemp(dir, fmt.Sprintf("order-%d-*.tmp", orderID))
	if err != nil {
		return err
	}
	name := tmp.Name()
	_, werr := tmp.WriteString(want)
	if werr == nil {
		werr = tmp.Sync()
	}
	if cerr := tmp.Close(); werr == nil {
		werr = cerr
	}
	if werr == nil {
		werr = os.Rename(name, filepath.Join(dir, fmt.Sprintf("order-%d.txt", orderID)))
	}
	if werr != nil {
		_ = os.Remove(name)
		return werr
	}
	return syncDir(dir)
}

func realSyncDir(dir string) error {
	d, err := os.Open(dir)
	if err != nil {
		return err
	}
	defer d.Close()
	return d.Sync()
}

// DeliverConfirmation is idempotent and never touches orders, payments or stock. On failure the order stands and the
// error is stored on the pending row for an operator.
func (d *DB) DeliverConfirmation(orderID int64) error { return d.deliver(orderID, realSyncDir) }

func (d *DB) deliver(orderID int64, syncDir func(string) error) error {
	var email string
	err := d.QueryRow("SELECT email FROM pending_confirmations WHERE order_id = ?", orderID).Scan(&email)
	if isNoRows(err) {
		return nil
	}
	if err != nil {
		return internal(err)
	}
	if err := publish(d.MailDir, orderID, confirmationBody(orderID, email), syncDir); err != nil {
		_, _ = d.Exec("UPDATE pending_confirmations SET error = ? WHERE order_id = ?", err.Error(), orderID)
		return err
	}
	return clearConfirmation(d.DB, orderID)
}

// RecoverConfirmations redelivers every pending row at startup and returns how many were delivered and how many still fail.
func (d *DB) RecoverConfirmations() (delivered, failing int) {
	rows, err := d.Query("SELECT order_id FROM pending_confirmations ORDER BY order_id")
	if err != nil {
		return 0, 0
	}
	var ids []int64
	for rows.Next() {
		var id int64
		if rows.Scan(&id) == nil {
			ids = append(ids, id)
		}
	}
	rows.Close()
	for _, id := range ids {
		if d.DeliverConfirmation(id) != nil {
			failing++
		} else {
			delivered++
		}
	}
	return
}

func ConfirmationPending(q Querier, orderID int64) bool {
	var n int
	_ = q.QueryRow("SELECT COUNT(*) FROM pending_confirmations WHERE order_id = ?", orderID).Scan(&n)
	return n > 0
}
