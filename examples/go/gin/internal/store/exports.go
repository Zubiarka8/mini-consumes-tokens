package store

import "ginstorefront/internal/models"

// Re-exports: the web layer imports only this package for the shared types.
type (
	Money         = models.Money
	User          = models.User
	Product       = models.Product
	Order         = models.Order
	ReturnRequest = models.ReturnRequest
)

const (
	RoleCustomer = models.RoleCustomer
	RoleSupport  = models.RoleSupport
	RoleManager  = models.RoleManager
)
