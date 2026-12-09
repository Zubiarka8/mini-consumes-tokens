package inventory

import "errors"

type Stock struct{ Quantities map[string]int }

func (s *Stock) Reserve(id string, quantity int) error {
	if quantity <= 0 || s.Quantities[id] < quantity {
		return errors.New("insufficient stock or invalid quantity")
	}
	s.Quantities[id] -= quantity
	return nil
}

func (s *Stock) Release(id string, quantity int) { s.Quantities[id] += quantity }
