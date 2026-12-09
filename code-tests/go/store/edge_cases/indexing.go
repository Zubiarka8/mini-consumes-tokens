// Package edge_cases contains isolated indexing examples, not application code.
package edge_cases

var StoreCurrency = "EUR"

const DefaultTaxPercent = 20

type PriceSource interface{ PriceCents() int }
type StoreItem struct {
	Name  string
	Price int
}

func (item StoreItem) PriceCents() int { return item.Price }

// SaleItem embeds StoreItem; Go uses composition instead of class inheritance.
type SaleItem struct {
	StoreItem
	Discount int
}

func (item SaleItem) DiscountedPrice() int { return item.PriceCents() - item.Discount }
func DisplayPrice(cents int, currency string) (string, int) {
	selectedCurrency := currency
	if selectedCurrency == "" {
		selectedCurrency = StoreCurrency
	}
	amount := cents / 100
	return selectedCurrency, amount
}
func Identity[T any](value T) T { return value }
