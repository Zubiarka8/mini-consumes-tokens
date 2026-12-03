extends CharacterBody2D

var health := 100

func total_damage(hits: Array) -> int:
	var total := 0
	for hit in hits:
		if hit.active:
			total += hit.power * hit.count
	return total

func heal(amount: int) -> void:
	health = min(health + amount, 100)
	if health == 100:
		emit_signal("healed")
		print("full health")
