class_name DialKnob
extends Control

signal held
signal turned(towards: float)
signal settled

const EXTENT := 40.0
const STEP := 0.1
const FINE_STEP := 0.01
const PAGE_STEP := 1.0
const PIXELS_PER_STEP := 4.0
const REACH := deg_to_rad(135)
const STRAIGHT_UP := -PI / 2
const RIM_RADIUS := 17.0
const RIM_WIDTH := 4.0
const FACE_RADIUS := 11.0
const ARC_POINTS := 32
const TURNS: Dictionary[StringName, int] = {
	&"ui_up": 1,
	&"ui_right": 1,
	&"ui_down": -1,
	&"ui_left": -1,
}
const PAGE_TURNS: Dictionary[StringName, int] = {
	&"ui_page_up": 1,
	&"ui_page_down": -1,
}

var setting := 0.0
var is_held := false
var is_unsettled := false
var grip := Vector2.ZERO
var setting_at_grip := 0.0


func _init() -> void:
	custom_minimum_size = Vector2(EXTENT, EXTENT)
	size = custom_minimum_size
	focus_mode = Control.FOCUS_ALL
	mouse_default_cursor_shape = Control.CURSOR_VSIZE


func show_setting(new_setting: float) -> void:
	setting = new_setting
	queue_redraw()
	queue_accessibility_update()


func turn(towards: float) -> void:
	is_unsettled = true
	turned.emit(towards)


func settle() -> void:
	if is_unsettled:
		is_unsettled = false
		settled.emit()


func let_go() -> void:
	is_held = false
	settle()


func responses() -> Dictionary[AccessibilityServer.AccessibilityAction, Callable]:
	return {AccessibilityServer.ACTION_SET_VALUE: turn_at_once}


func turn_at_once(towards: float) -> void:
	turn(towards)
	settle()


func list_as_slider() -> void:
	var element := get_accessibility_element()
	var limit := Board.dial_limit()
	ScreenReader.list_as(self, AccessibilityServer.ROLE_SLIDER)
	AccessibilityServer.update_set_num_value(element, setting)
	AccessibilityServer.update_set_num_range(element, -limit, limit)
	AccessibilityServer.update_set_num_step(element, FINE_STEP)
	ScreenReader.offer_responses(self)


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		accept_event()
		if event.pressed:
			is_held = true
			grip = event.position
			setting_at_grip = setting
			held.emit()
		else:
			let_go()
	elif event is InputEventMouseMotion and is_held:
		accept_event()
		var travel: Vector2 = event.position - grip
		var steps := roundf((travel.x - travel.y) / PIXELS_PER_STEP)
		turn(setting_at_grip + steps * STEP)
	elif event is InputEventKey:
		respond_to_key(event)


func respond_to_key(event: InputEventKey) -> void:
	var step := FINE_STEP if event.shift_pressed else STEP
	if not respond_to_turn(event, TURNS, step):
		respond_to_turn(event, PAGE_TURNS, PAGE_STEP)


func respond_to_turn(event: InputEventKey, turns: Dictionary[StringName, int], step: float) -> bool:
	for action in turns:
		if event.is_action_pressed(action, true):
			accept_event()
			turn(setting + turns[action] * step)
			return true
		if event.is_action_released(action):
			accept_event()
			settle()
			return true
	return false


func _notification(what: int) -> void:
	ScreenReader.report_part_in_view(self, what)
	if what == NOTIFICATION_FOCUS_EXIT:
		settle()
	if what == NOTIFICATION_FOCUS_ENTER or what == NOTIFICATION_FOCUS_EXIT:
		queue_redraw()
	if what == NOTIFICATION_ACCESSIBILITY_UPDATE and accessibility_name:
		list_as_slider()


func _draw() -> void:
	var middle := size / 2
	var angle := STRAIGHT_UP + clampf(setting / Board.dial_limit(), -1, 1) * REACH
	draw_arc(
		middle, RIM_RADIUS, STRAIGHT_UP - REACH, STRAIGHT_UP + REACH, ARC_POINTS,
		Palette.LINE, RIM_WIDTH, true
	)
	if not is_zero_approx(setting):
		draw_arc(
			middle, RIM_RADIUS, STRAIGHT_UP, angle, ARC_POINTS, Palette.FORWARD, RIM_WIDTH, true
		)
	draw_circle(middle, FACE_RADIUS, Palette.PART_EDGE, true, -1, true)
	draw_line(middle, middle + Vector2.from_angle(angle) * FACE_RADIUS, Palette.TEXT, 3, true)
	if has_focus(true):
		draw_rect(Rect2(Vector2.ZERO, size).grow(1), Palette.TEXT, false, 2, true)
