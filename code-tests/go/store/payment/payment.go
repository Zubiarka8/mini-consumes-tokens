package payment

import "errors"

type Gateway interface {
	Charge(amount int) error
	Refund(amount int) error
}

type FakeGateway struct {
	Decline  bool
	Charged  int
	Refunded int
}

func (g *FakeGateway) Charge(amount int) error {
	if g.Decline {
		return errors.New("payment declined")
	}
	g.Charged += amount
	return nil
}

func (g *FakeGateway) Refund(amount int) error { g.Refunded += amount; return nil }
