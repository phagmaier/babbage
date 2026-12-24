class_name CheckPlayer

var window: Window


func _init(for_window: Window) -> void:
	window = for_window


func center(control: Control) -> Vector2:
	return control.get_global_rect().get_center()


func move_mouse(to: Vector2, is_held := false) -> void:
	var motion := InputEventMouseMotion.new()
	motion.position = to
	motion.global_position = to
	motion.button_mask = MOUSE_BUTTON_MASK_LEFT if is_held else 0
	window.push_input(motion)


func set_button(at: Vector2, is_pressed: bool) -> void:
	var button := InputEventMouseButton.new()
	button.position = at
	button.global_position = at
	button.button_index = MOUSE_BUTTON_LEFT
	button.button_mask = MOUSE_BUTTON_MASK_LEFT if is_pressed else 0
	button.pressed = is_pressed
	window.push_input(button)


func click(at: Vector2) -> void:
	move_mouse(at)
	set_button(at, true)
	set_button(at, false)


func drag(from: Vector2, to: Vector2) -> void:
	move_mouse(from)
	set_button(from, true)
	move_mouse(from.lerp(to, 0.5), true)
	move_mouse(to, true)
	set_button(to, false)


func turn_wheel(at: Vector2, direction: MouseButton, with_shift := false) -> void:
	for is_pressed: bool in [true, false]:
		var wheel := InputEventMouseButton.new()
		wheel.position = at
		wheel.global_position = at
		wheel.button_index = direction
		wheel.factor = 1.0
		wheel.shift_pressed = with_shift
		wheel.pressed = is_pressed
		window.push_input(wheel)


func press(key: Key, with_shift := false, with_control := false) -> void:
	for is_pressed: bool in [true, false]:
		var event := InputEventKey.new()
		event.keycode = key
		event.physical_keycode = key
		event.shift_pressed = with_shift
		event.ctrl_pressed = with_control
		event.pressed = is_pressed
		window.push_input(event)


func type(text: String) -> void:
	for character in text:
		var event := InputEventKey.new()
		event.unicode = character.unicode_at(0)
		event.pressed = true
		window.push_input(event)


func tab_to(control: Control) -> bool:
	for attempt in 100:
		if window.gui_get_focus_owner() == control:
			return true
		press(KEY_TAB)
	return false
