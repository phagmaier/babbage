class_name ScrollView
extends ScrollContainer

const KEYBOARD_STEP := 48
const DIRECTIONS := {
	&"ui_left": Vector2.LEFT,
	&"ui_right": Vector2.RIGHT,
	&"ui_up": Vector2.UP,
	&"ui_down": Vector2.DOWN,
}

@export var always_takes_focus := false


func _ready() -> void:
	for bar: ScrollBar in [get_h_scroll_bar(), get_v_scroll_bar()]:
		bar.changed.connect(offer_focus)
	focus_entered.connect(mark_own_focus)
	focus_exited.connect(mark_own_focus)
	focus_exited.connect(offer_focus)
	offer_focus()


func mark_own_focus() -> void:
	draw_focus_border = has_focus()


func offer_focus() -> void:
	if always_takes_focus or can_slide_sideways() or can_slide_up_and_down():
		focus_mode = Control.FOCUS_ALL
	elif not has_focus():
		focus_mode = Control.FOCUS_NONE


func can_slide_sideways() -> bool:
	var bar := get_h_scroll_bar()
	return horizontal_scroll_mode != SCROLL_MODE_DISABLED and bar.max_value > bar.page


func can_slide_up_and_down() -> bool:
	var bar := get_v_scroll_bar()
	return vertical_scroll_mode != SCROLL_MODE_DISABLED and bar.max_value > bar.page


func slide(by: Vector2) -> Vector2:
	var before := Vector2(scroll_horizontal, scroll_vertical)
	scroll_horizontal += roundi(by.x)
	scroll_vertical += roundi(by.y)
	return Vector2(scroll_horizontal, scroll_vertical) - before


func _gui_input(event: InputEvent) -> void:
	if not has_focus():
		return
	for action: StringName in DIRECTIONS:
		if event.is_action_pressed(action, true):
			var direction: Vector2 = DIRECTIONS[action]
			if can_slide_sideways() if direction.x else can_slide_up_and_down():
				accept_event()
				slide(direction * KEYBOARD_STEP)
