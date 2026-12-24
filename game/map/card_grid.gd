class_name CardGrid
extends Container

const GAP := 16.0


func _get_minimum_size() -> Vector2:
	var rows := ceilf(get_child_count() / float(column_count()))
	return Vector2(LevelCard.EXTENT.x, rows * (LevelCard.EXTENT.y + GAP) - GAP)


func _notification(what: int) -> void:
	if what == NOTIFICATION_RESIZED:
		update_minimum_size()
	elif what == NOTIFICATION_SORT_CHILDREN:
		arrange()


func column_count() -> int:
	return maxi(1, floori((size.x + GAP) / (LevelCard.EXTENT.x + GAP)))


func arrange() -> void:
	var columns := column_count()
	var extent := Vector2(floorf((size.x + GAP) / columns - GAP), LevelCard.EXTENT.y)
	for place in get_child_count():
		var cell := Vector2(place % columns, floori(place / float(columns)))
		fit_child_in_rect(get_child(place), Rect2(cell * (extent + Vector2(GAP, GAP)), extent))
