class_name CodeEditor
extends CodeEdit

signal run_requested
signal left
signal typing_changed

const MISTAKE_COLOR := Color(Palette.FAIL, 0.25)
const NO_COLOR := Color(0, 0, 0, 0)
const KEYS_HELD_WITH_OTHERS: Array[Key] = [KEY_SHIFT, KEY_CTRL, KEY_ALT, KEY_META]
const ENTER_KEYS: Array[Key] = [KEY_ENTER, KEY_KP_ENTER]

var is_typing := false


func _ready() -> void:
	context_menu_enabled = false
	draw_tabs = true
	gutters_draw_line_numbers = true
	highlight_current_line = true
	indent_automatic = true
	indent_use_spaces = true
	focus_entered.connect(set_typing.bind(false))


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.is_pressed():
		set_typing(true)
	var key := event as InputEventKey
	if not key or not key.pressed:
		return
	if key.keycode in ENTER_KEYS and key.is_command_or_control_pressed():
		accept_event()
		run_requested.emit()
	elif key.is_action_pressed(&"ui_cancel"):
		accept_event()
		left.emit()
	elif not is_typing and key.is_action_pressed(&"ui_focus_prev", true, true):
		accept_event()
		find_prev_valid_focus().grab_focus()
	elif not is_typing and key.is_action_pressed(&"ui_focus_next", true, true):
		accept_event()
		find_next_valid_focus().grab_focus()
	elif key.keycode not in KEYS_HELD_WITH_OTHERS:
		set_typing(true)


func set_typing(is_now_typing: bool) -> void:
	is_typing = is_now_typing
	typing_changed.emit()


func mark_line(line: int) -> void:
	var has_mark := line >= 0 and line < get_line_count()
	highlight_current_line = not has_mark
	for index in get_line_count():
		set_line_background_color(index, MISTAKE_COLOR if index == line else NO_COLOR)
	if has_mark:
		set_caret_line(line)
		set_caret_column(get_line(line).length())


func responses() -> Dictionary[AccessibilityServer.AccessibilityAction, Callable]:
	return {
		AccessibilityServer.ACTION_SET_VALUE: replace_text,
		AccessibilityServer.ACTION_REPLACE_SELECTED_TEXT: insert_text_at_caret,
	}


func replace_text(new_text: String) -> void:
	text = new_text
	text_changed.emit()


func _notification(what: int) -> void:
	if what == NOTIFICATION_ACCESSIBILITY_UPDATE:
		ScreenReader.offer_responses(self)
