extends Panel

const SPACING := 24


func _ready() -> void:
	add_theme_stylebox_override(&"panel", GameTheme.box(Palette.BOARD, Palette.LINE, 1))


func _draw() -> void:
	for x in range(SPACING, int(size.x), SPACING):
		for y in range(SPACING, int(size.y), SPACING):
			draw_rect(Rect2(x, y, 2, 2), Palette.LINE)
