// Package models holds the row types, Money and the status vocabulary shared by the store and the web layer.
package models

import "fmt"

// Money is an amount in cents.
type Money int64

const CurrencySymbol = "$"

func (m Money) String() string {
	sign := ""
	if m < 0 {
		sign, m = "-", -m
	}
	return fmt.Sprintf("%s%s%d.%02d", sign, CurrencySymbol, m/100, m%100)
}

const (
	RoleCustomer = "customer"
	RoleSupport  = "support"
	RoleManager  = "manager"
)

const (
	StatusPending   = "Pending"
	StatusPacked    = "Packed"
	StatusInTransit = "In transit"
	StatusDelivered = "Delivered"
	StatusCancelled = "Cancelled"
	StatusRequested = "Requested"
	StatusApproved  = "Approved"
	StatusRejected  = "Rejected"
)

type Plan struct {
	ID              int64
	Code, Name      string
	MonthlyFee      Money
	DiscountPercent int64
	FreeShipping    bool
}

type User struct {
	ID                int64
	Email, Name, Role string
	Plan              *Plan
}

func (u *User) IsMember() bool { return u != nil && u.Plan != nil }
func (u *User) IsStaff() bool  { return u != nil && u.Role != RoleCustomer }

type Address struct {
	ID                      int64
	Line1, City, PostalCode string
	IsDefault               bool
}

type Image struct{ Path, Alt string }

type Product struct {
	ID               int64
	Category         string
	Name, Slug       string
	Description      string
	ShortDescription string
	Price            Money
	Stock            int64
	MembersOnly      bool
	Images           []Image
}

type CartLine struct {
	ProductID int64
	Slug      string
	Name      string
	UnitPrice Money
	Quantity  int64
	Total     Money
}

type OrderLine struct {
	ID, ProductID, Quantity, Returned int64
	Name                              string
	UnitPrice                         Money
}

type Event struct{ Status, Note, At string }

type Order struct {
	ID, UserID, PolicyVersion     int64
	Status, Tracking, DeliveredAt string
	Subtotal, Discount, Shipping  Money
	Total, Refunded               Money
	CreatedAt                     string
	Lines                         []OrderLine
	Events                        []Event
}

type ReturnRequest struct {
	ID, OrderID int64
	Status      string
	Refund      Money
}

type Coupon struct {
	ID                      int64
	Code, Kind              string
	Value, MinSubtotalCents int64
	MembersOnly             bool
	ValidFrom, ValidUntil   string
	MaxRedemptions          *int64
	Redemptions             int64
}

type Policy struct {
	ID, Version, WindowDays, FeePercent int64
	Active                              bool
	Summary                             string
}
