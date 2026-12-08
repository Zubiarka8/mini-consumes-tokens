package main

import (
	"example.com/mct/store/catalog"
	"example.com/mct/store/inventory"
	"example.com/mct/store/orders"
	"example.com/mct/store/payment"
	"fmt"
	"log"
	"os"
)

func main() {
	products := &catalog.MemoryRepository{Products: []catalog.Product{{ID: "book", Name: "Go Book", PriceCents: 1500}}}
	query := ""
	if len(os.Args) > 1 {
		query = os.Args[1]
	}
	for _, product := range products.Search(query) {
		fmt.Printf("%s: %d cents\n", product.Name, product.PriceCents)
	}
	checkout := orders.Checkout{Products: products, Stock: &inventory.Stock{Quantities: map[string]int{"book": 3}}, Payments: &payment.FakeGateway{}}
	order, err := checkout.Place("book", 1)
	if err != nil {
		log.Fatal(err)
	}
	fmt.Printf("Order: %s, %d cents\n", order.Status, order.TotalCents)
}
