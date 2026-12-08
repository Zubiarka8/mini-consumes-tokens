package orders

import (
	"errors"
	"example.com/mct/store/catalog"
	"example.com/mct/store/inventory"
	"example.com/mct/store/payment"
)

type Order struct {
	ProductID  string
	Quantity   int
	TotalCents int
	Status     string
}

type Checkout struct {
	Products catalog.Repository
	Stock    *inventory.Stock
	Payments payment.Gateway
}

func (c *Checkout) Place(productID string, quantity int) (*Order, error) {
	product, found := c.Products.Find(productID)
	if !found {
		return nil, errors.New("product not found")
	}
	if err := c.Stock.Reserve(productID, quantity); err != nil {
		return nil, err
	}
	total := product.PriceCents * quantity
	if err := c.Payments.Charge(total); err != nil {
		c.Stock.Release(productID, quantity)
		return nil, err
	}
	return &Order{ProductID: productID, Quantity: quantity, TotalCents: total, Status: "paid"}, nil
}

func (c *Checkout) Close(order *Order, status string) error {
	if order == nil || order.Status != "paid" || (status != "cancelled" && status != "returned") {
		return errors.New("invalid order transition")
	}
	if err := c.Payments.Refund(order.TotalCents); err != nil {
		return err
	}
	c.Stock.Release(order.ProductID, order.Quantity)
	order.Status = status
	return nil
}

func Revenue(orders []*Order) int {
	total := 0
	for _, order := range orders {
		if order.Status == "paid" {
			total += order.TotalCents
		}
	}
	return total
}
