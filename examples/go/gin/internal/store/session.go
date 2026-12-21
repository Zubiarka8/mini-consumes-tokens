package store

import "database/sql"

// Session is the server-side record behind the session cookie: login state, form token and one flash message.
type Session struct {
	Token  string
	UserID int64
	CSRF   string
	Flash  string
}

func NewSession(q Querier) (*Session, error) {
	s := &Session{Token: RandomToken(), CSRF: RandomToken()}
	_, err := q.Exec("INSERT INTO sessions (token, csrf) VALUES (?, ?)", s.Token, s.CSRF)
	return s, internal(err)
}

func LoadSession(q Querier, token string) (*Session, error) {
	var uid sql.NullInt64
	var flash sql.NullString
	s := &Session{Token: token}
	err := q.QueryRow("SELECT user_id, csrf, flash FROM sessions WHERE token = ?", token).Scan(&uid, &s.CSRF, &flash)
	if isNoRows(err) {
		return nil, nil
	}
	if err != nil {
		return nil, internal(err)
	}
	s.UserID, s.Flash = uid.Int64, flash.String
	return s, nil
}

func SetFlash(q Querier, token, msg string) error {
	_, err := q.Exec("UPDATE sessions SET flash = ? WHERE token = ?", msg, token)
	return internal(err)
}

func DeleteSession(q Querier, token string) error {
	_, err := q.Exec("DELETE FROM sessions WHERE token = ?", token)
	return internal(err)
}
