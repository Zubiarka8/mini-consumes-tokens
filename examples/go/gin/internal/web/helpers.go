package web

import (
	"database/sql"
	"errors"

	"ginstorefront/internal/store"
)

type sqlTx = sql.Tx

// fieldOf returns the message and input name of a rejected field, or empty strings.
func fieldOf(err error) (string, string) {
	var se *store.StoreError
	if errors.As(err, &se) && !se.Internal {
		return se.Msg, se.Field
	}
	return "", ""
}
