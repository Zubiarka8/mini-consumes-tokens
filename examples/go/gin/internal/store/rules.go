package store

import (
	"crypto/sha256"
	"crypto/subtle"
	"encoding/hex"
	"strconv"
	"strings"
)

// Field rules. static/js/store.js applies the same rules, with the same messages, in the browser.
const (
	QuantityMessage = "Enter a number from 1 to 99."
	PasswordRule    = "Use 8 to 64 digits (0-9) only: no letters, spaces or symbols."
	LoginFailed     = "Email or password is incorrect."
	PriceMessage    = "Enter a price like 12.50."
	CodeMessage     = "Use 3 to 20 letters or digits."
	WholeMessage    = "Enter a whole number."
	DateMessage     = "Enter a date like 2030-01-31."
	CardMessage     = "Enter a 16-digit card number."
)

func isDigits(s string) bool {
	for i := 0; i < len(s); i++ {
		if s[i] < '0' || s[i] > '9' {
			return false
		}
	}
	return true
}

func isAlnum(s string) bool {
	for i := 0; i < len(s); i++ {
		c := s[i]
		if !(c >= '0' && c <= '9' || c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z') {
			return false
		}
	}
	return true
}

// Required returns a message when value is blank.
func Required(value, noun string) string {
	if strings.TrimSpace(value) == "" {
		return "Enter " + noun + "."
	}
	return ""
}

func EmailRule(value string) string {
	if value == "" {
		return "Enter your email address."
	}
	local, domain, ok := strings.Cut(value, "@")
	dot := strings.LastIndex(domain, ".")
	valid := ok && len(value) <= 254 && local != "" && !strings.Contains(domain, "@") &&
		!strings.ContainsAny(value, " \t\r\n") && dot > 0 && len(domain)-dot-1 >= 2
	if valid {
		for _, c := range domain[dot+1:] {
			if !(c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z') {
				valid = false
			}
		}
	}
	if !valid {
		return "Enter a valid email address, like name@example.com."
	}
	return ""
}

func IsValidPassword(value string) bool {
	return len(value) >= 8 && len(value) <= 64 && isDigits(value)
}

func PasswordRuleCheck(value string) string {
	switch {
	case value == "":
		return "Enter a password."
	case !IsValidPassword(value):
		return PasswordRule
	}
	return ""
}

// ParseQuantity accepts 1 to 99, or 0 to 99 when allowZero.
func ParseQuantity(value string, allowZero bool) (int64, bool) {
	text := strings.TrimSpace(value)
	if text == "" || len(text) > 3 || !isDigits(text) {
		return 0, false
	}
	n, _ := strconv.ParseInt(text, 10, 64)
	return n, n <= 99 && (allowZero || n >= 1)
}

func CardRule(value string) string {
	digits := strings.ReplaceAll(value, " ", "")
	if len(digits) != 16 || !isDigits(digits) {
		return CardMessage
	}
	return ""
}

// ParsePrice parses 12, 12.5 or 12.50 into cents above zero.
func ParsePrice(value string) (int64, bool) {
	text := strings.TrimSpace(value)
	whole, fraction, _ := strings.Cut(text, ".")
	if whole == "" || len(whole) > 6 || len(fraction) > 2 || !isDigits(whole) || !isDigits(fraction) || strings.HasSuffix(text, ".") {
		return 0, false
	}
	w, _ := strconv.ParseInt(whole, 10, 64)
	// Pad the fraction on the right with zeros: ".5" is 50 cents, ".05" is 5.
	f, _ := strconv.ParseInt(fraction+strings.Repeat("0", 2-len(fraction)), 10, 64)
	cents := w*100 + f
	return cents, cents > 0
}

// ParseWhole parses up to six digits inside min..max.
func ParseWhole(value string, min, max int64) (int64, bool) {
	text := strings.TrimSpace(value)
	if text == "" || len(text) > 6 || !isDigits(text) {
		return 0, false
	}
	n, _ := strconv.ParseInt(text, 10, 64)
	return n, n >= min && n <= max
}

func IsCode(value string) bool { return len(value) >= 3 && len(value) <= 20 && isAlnum(value) }

// DateShape checks YYYY-MM-DD only; the calendar check is made by SQLite.
func DateShape(value string) bool {
	if len(value) != 10 {
		return false
	}
	for i := 0; i < 10; i++ {
		if i == 4 || i == 7 {
			if value[i] != '-' {
				return false
			}
		} else if value[i] < '0' || value[i] > '9' {
			return false
		}
	}
	return true
}

const rounds = 20_000

func derive(password, salt string) string {
	sum := sha256.Sum256([]byte(salt + password))
	for i := 0; i < rounds; i++ {
		sum = sha256.Sum256(append(sum[:], salt...))
	}
	return hex.EncodeToString(sum[:])
}

// HashPassword is salted, iterated SHA-256: a demo stand-in for Argon2 or bcrypt.
func HashPassword(password string) string {
	salt := randomHex(16)
	return salt + ":" + derive(password, salt)
}

func VerifyPassword(password, stored string) bool {
	salt, hash, ok := strings.Cut(stored, ":")
	return ok && subtle.ConstantTimeCompare([]byte(derive(password, salt)), []byte(hash)) == 1
}

func trim(s string) string { return strings.TrimSpace(s) }
