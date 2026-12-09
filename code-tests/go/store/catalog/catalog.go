package catalog

import "strings"

type Product struct {
	ID         string
	Name       string
	PriceCents int
}

type Repository interface {
	Find(id string) (Product, bool)
	Search(query string) []Product
}

type MemoryRepository struct{ Products []Product }

func (r *MemoryRepository) Find(id string) (Product, bool) {
	for _, product := range r.Products {
		if product.ID == id {
			return product, true
		}
	}
	return Product{}, false
}

func (r *MemoryRepository) Search(query string) []Product {
	var result []Product
	for _, product := range r.Products {
		if strings.Contains(strings.ToLower(product.Name), strings.ToLower(query)) {
			result = append(result, product)
		}
	}
	return result
}
