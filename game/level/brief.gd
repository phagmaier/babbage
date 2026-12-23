class_name Brief
extends ScrollContainer

const KEYBOARD_STEP := 48


func _gui_input(event: InputEvent) -> void:
	if not has_focus():
		return
	if event.is_action_pressed(&"ui_down", true):
		accept_event()
		scroll_vertical += KEYBOARD_STEP
	elif event.is_action_pressed(&"ui_up", true):
		accept_event()
		scroll_vertical -= KEYBOARD_STEP
