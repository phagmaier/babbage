class_name RemoveButton
extends LockableButton

const EXTENT := Vector2(26, 26)
const ARM := 4.0


static func create(title: String) -> RemoveButton:
	var button := RemoveButton.new()
	button.accessibility_name = "Remove %s" % title
	button.tooltip_text = "Remove"
	button.flat = true
	button.size = EXTENT
	return button


func _draw() -> void:
	var color := Palette.FAIL if is_hovered() else Palette.MUTED
	var center := EXTENT / 2
	draw_line(center - Vector2(ARM, ARM), center + Vector2(ARM, ARM), color, 2, true)
	draw_line(center + Vector2(-ARM, ARM), center + Vector2(ARM, -ARM), color, 2, true)
