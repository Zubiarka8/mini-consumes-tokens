package orders_test

import (
	"example.com/mct/store/catalog"
	"example.com/mct/store/inventory"
	"example.com/mct/store/orders"
	"example.com/mct/store/payment"
	"testing"
)

func setup() (*orders.Checkout, *inventory.Stock, *payment.FakeGateway) {
	products := &catalog.MemoryRepository{Products: []catalog.Product{{ID: "book", Name: "Go Book", PriceCents: 1500}}}
	stock := &inventory.Stock{Quantities: map[string]int{"book": 3}}
	gateway := &payment.FakeGateway{}
	return &orders.Checkout{Products: products, Stock: stock, Payments: gateway}, stock, gateway
}

func TestBrowseAndCheckout(t *testing.T) {
	checkout, stock, gateway := setup()
	if len(checkout.Products.Search("BOOK")) != 1 {
		t.Fatal("case-insensitive search failed")
	}
	order, err := checkout.Place("book", 2)
	if err != nil {
		t.Fatal(err)
	}
	if order.TotalCents != 3000 || order.Status != "paid" || stock.Quantities["book"] != 1 || gateway.Charged != 3000 {
		t.Fatal("checkout state incorrect")
	}
	if orders.Revenue([]*orders.Order{order}) != 3000 {
		t.Fatal("revenue incorrect")
	}
}

func TestFailedCheckoutPreservesStock(t *testing.T) {
	checkout, stock, gateway := setup()
	for _, quantity := range []int{0, -1, 4} {
		if _, err := checkout.Place("book", quantity); err == nil {
			t.Fatal("invalid quantity accepted")
		}
	}
	if _, err := checkout.Place("missing", 1); err == nil {
		t.Fatal("unknown product accepted")
	}
	gateway.Decline = true
	if _, err := checkout.Place("book", 1); err == nil {
		t.Fatal("declined payment accepted")
	}
	if stock.Quantities["book"] != 3 || gateway.Charged != 0 {
		t.Fatal("failed checkout changed stock or payment")
	}
}

func TestCancelAndReturn(t *testing.T) {
	for _, status := range []string{"cancelled", "returned"} {
		t.Run(status, func(t *testing.T) {
			checkout, stock, gateway := setup()
			order, err := checkout.Place("book", 1)
			if err != nil {
				t.Fatal(err)
			}
			if err := checkout.Close(order, status); err != nil {
				t.Fatal(err)
			}
			if order.Status != status || stock.Quantities["book"] != 3 || gateway.Refunded != 1500 || orders.Revenue([]*orders.Order{order}) != 0 {
				t.Fatal("closing order failed")
			}
			if checkout.Close(order, status) == nil {
				t.Fatal("duplicate transition accepted")
			}
		})
	}
}
