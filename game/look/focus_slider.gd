class_name FocusSlider
extends HSlider


func _draw() -> void:
	if has_focus(true):
		draw_rect(Rect2(Vector2.ZERO, size).grow(2), Palette.TEXT, false, 2)
