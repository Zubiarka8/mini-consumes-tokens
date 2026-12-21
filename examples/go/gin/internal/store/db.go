// Package store holds the domain rules and the SQLite persistence of the storefront.
package store

import (
	"crypto/rand"
	"database/sql"
	"embed"
	"encoding/hex"
	"errors"
	"fmt"
	"net/url"
	"sort"
	"strings"

	_ "modernc.org/sqlite"
)

//go:embed migrations/*.sql
var migrations embed.FS

// Querier is satisfied by *sql.DB and *sql.Tx, so domain functions run inside the caller's transaction.
type Querier interface {
	Exec(query string, args ...any) (sql.Result, error)
	Query(query string, args ...any) (*sql.Rows, error)
	QueryRow(query string, args ...any) *sql.Row
}

// StoreError separates a rejected request (Field names the input at fault) from an internal failure.
type StoreError struct {
	Msg      string
	Field    string
	Internal bool
}

func (e *StoreError) Error() string { return e.Msg }

func Reject(msg string) error            { return &StoreError{Msg: msg} }
func FieldError(msg, field string) error { return &StoreError{Msg: msg, Field: field} }

// internal wraps a database failure so the web layer answers 503, not 422 or 404.
func internal(err error) error {
	if err == nil {
		return nil
	}
	var se *StoreError
	if errors.As(err, &se) {
		return err
	}
	return &StoreError{Msg: "The store is temporarily unavailable. Please try again.", Internal: true}
}

type DB struct {
	*sql.DB
	MailDir string
}

// Open applies the migrations in order. Transactions begin with BEGIN IMMEDIATE, so writers are serialized by SQLite.
func Open(path, mailDir string) (*DB, error) {
	dsn := "file:" + url.PathEscape(path) + "?_txlock=immediate&_pragma=busy_timeout(15000)&_pragma=foreign_keys(1)&_pragma=journal_mode(WAL)"
	sdb, err := sql.Open("sqlite", dsn)
	if err != nil {
		return nil, err
	}
	d := &DB{DB: sdb, MailDir: mailDir}
	return d, d.migrate()
}

func (d *DB) migrate() error {
	var version int
	if err := d.QueryRow("PRAGMA user_version").Scan(&version); err != nil {
		return err
	}
	files, err := migrations.ReadDir("migrations")
	if err != nil {
		return err
	}
	names := []string{}
	for _, f := range files {
		names = append(names, f.Name())
	}
	sort.Strings(names)
	for i := version; i < len(names); i++ {
		sqlText, _ := migrations.ReadFile("migrations/" + names[i])
		err := d.Tx(func(tx *sql.Tx) error {
			if _, err := tx.Exec(string(sqlText)); err != nil {
				return err
			}
			_, err := tx.Exec(fmt.Sprintf("PRAGMA user_version = %d", i+1))
			return err
		})
		if err != nil {
			return fmt.Errorf("migration %s: %w", names[i], err)
		}
	}
	return nil
}

// Tx runs fn in one transaction: an error or a failed commit rolls everything back.
func (d *DB) Tx(fn func(tx *sql.Tx) error) error {
	tx, err := d.Begin()
	if err != nil {
		return internal(err)
	}
	if err := fn(tx); err != nil {
		_ = tx.Rollback()
		return internal(err)
	}
	if err := tx.Commit(); err != nil {
		_ = tx.Rollback()
		return internal(err)
	}
	return nil
}

func randomHex(n int) string {
	b := make([]byte, n)
	_, _ = rand.Read(b)
	return hex.EncodeToString(b)
}

// RandomToken returns a 32-character session or form token.
func RandomToken() string { return randomHex(16) }

func Slug(name string) string { return strings.Join(strings.Fields(strings.ToLower(name)), "-") }
