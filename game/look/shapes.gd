class_name Shapes


static func diamond(center: Vector2, reach: float) -> PackedVector2Array:
	return PackedVector2Array([
		center + Vector2.UP * reach,
		center + Vector2.RIGHT * reach,
		center + Vector2.DOWN * reach,
		center + Vector2.LEFT * reach,
	])
