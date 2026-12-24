class_name BoardScroll
extends ScrollView

signal slid(by: Vector2)

const NOWHERE := Vector2.INF
const EDGE_REACH := 40.0
const EDGE_SPEED := 900.0
const TURNS_PER_PAGE := 8.0
const ROOM_BESIDE := 24.0
const WHEEL_DIRECTIONS := {
	MOUSE_BUTTON_WHEEL_LEFT: -1.0,
	MOUSE_BUTTON_WHEEL_RIGHT: 1.0,
	MOUSE_BUTTON_WHEEL_UP: -1.0,
	MOUSE_BUTTON_WHEEL_DOWN: 1.0,
}

var surroundings: ScrollView
var held_at := NOWHERE
var carried_to := NOWHERE

@onready var field: Control = %Field


func _ready() -> void:
	super()
	theme_type_variation = GameTheme.BOARD_SCROLL
	surroundings = find_surroundings()
	field.gui_input.connect(respond_to_mouse)
	put_down()


func find_surroundings() -> ScrollView:
	var above := get_parent()
	while above and above is not ScrollView:
		above = above.get_parent()
	return above


func bar_height() -> float:
	return get_h_scroll_bar().get_combined_minimum_size().y


func make_field_reach(width: float) -> void:
	field.custom_minimum_size.x = width
	update_minimum_size()
	get_combined_minimum_size()
	get_h_scroll_bar().max_value = width


func reveal(place: Rect2) -> void:
	var left := place.position.x - ROOM_BESIDE
	var right := place.end.x + ROOM_BESIDE
	if right > scroll_horizontal + size.x:
		scroll_horizontal = ceili(right - size.x)
	if left < scroll_horizontal:
		scroll_horizontal = floori(left)


func look_around(by: Vector2) -> void:
	var done := Vector2(slide(Vector2(by.x, 0)).x, 0)
	if surroundings:
		done.y = surroundings.slide(Vector2(0, by.y)).y
	if done:
		slid.emit(done)


func carry_to(pointer: Vector2) -> void:
	carried_to = pointer
	set_process(true)


func put_down() -> void:
	carried_to = NOWHERE
	set_process(false)


func _process(delta: float) -> void:
	var view := get_global_rect()
	var push := Vector2(push_at(carried_to.x, view.position.x, view.end.x), 0)
	if surroundings:
		var outer := surroundings.get_global_rect()
		push.y = push_at(carried_to.y, outer.position.y, outer.end.y)
	look_around(push * EDGE_SPEED * delta)


func push_at(pointer: float, start: float, end: float) -> float:
	var past_start := clampf((start + EDGE_REACH - pointer) / EDGE_REACH, 0, 1)
	var past_end := clampf((pointer - end + EDGE_REACH) / EDGE_REACH, 0, 1)
	return past_end - past_start


func respond_to_mouse(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		drag_view(event)
	elif event is InputEventPanGesture:
		if absf(event.delta.x) > absf(event.delta.y):
			turn_sideways(event.delta.x)
	elif event is InputEventMouseButton:
		if event.button_index == MOUSE_BUTTON_LEFT:
			held_at = event.global_position if event.pressed else NOWHERE
		elif event.pressed and event.button_index in WHEEL_DIRECTIONS and not is_for_surroundings(event):
			turn_sideways(WHEEL_DIRECTIONS[event.button_index] * event.factor)


func drag_view(event: InputEventMouseMotion) -> void:
	if held_at.is_finite() and event.button_mask & MOUSE_BUTTON_MASK_LEFT:
		look_around(held_at - event.global_position)
		held_at = event.global_position


func is_for_surroundings(event: InputEventMouseButton) -> bool:
	var is_upright := event.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]
	return (
		is_upright
		and not event.shift_pressed
		and surroundings != null
		and surroundings.can_slide_up_and_down()
	)


func turn_sideways(turns: float) -> void:
	if can_slide_sideways():
		field.accept_event()
		look_around(Vector2(turns * size.x / TURNS_PER_PAGE, 0))
