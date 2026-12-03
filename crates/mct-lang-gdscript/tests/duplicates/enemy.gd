extends CharacterBody2D

func total_loot(drops: Array) -> int:
	var amount := 0
	for drop in drops:
		if drop.active:
			amount += drop.value * drop.stack
	return amount

func patrol(points: Array) -> void:
	for point in points:
		position = position.move_toward(point, 4.0)
		await get_tree().process_frame
		look_at(point)
