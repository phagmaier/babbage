class_name PartView
extends NodeView

signal grabbed(part: PartView)
signal moved(part: PartView)
signal settled(part: PartView)
signal removal_requested(part: PartView)
signal turned(part: PartView, dial: int, towards: float)
signal typed(part: PartView, dial: int, text: String)

const EXTENT := Vector2(144, 84)
const KEYBOARD_STEP := 24.0
const MARGIN := Vector2(16, 8)
const FIRST_INPUT_TOP := 9.0
const INPUT_SPACING := 34.0
const DIRECTIONS := {
	&"ui_left": Vector2.LEFT,
	&"ui_right": Vector2.RIGHT,
	&"ui_up": Vector2.UP,
	&"ui_down": Vector2.DOWN,
}
const ORDINALS: Array[String] = ["First", "Second", "Third"]

var remove_button := Button.new()
var grab_offset := Vector2.ZERO
var is_grabbed := false
var home := Vector2.ZERO
var dials: Array[DialControl] = []


static func create(id: int, part_title: String, input_count: int) -> PartView:
	var view := PartView.new()
	view.build(id, part_title, input_count)
	return view


func build(id: int, part_title: String, input_count: int) -> void:
	prepare_part(id, part_title, EXTENT)
	title_label.position = Vector2(TITLE_LEFT, 8)
	value_labels[0].position = Vector2(TITLE_LEFT, 44)
	for slot in input_count:
		add_input_port(
			"%s input of %s" % [ORDINALS[slot], part_title],
			Vector2(-PORT_OVERHANG, FIRST_INPUT_TOP + slot * INPUT_SPACING)
		)
	add_output_port(part_title, Vector2(EXTENT.x - PORT_OVERHANG, FIRST_INPUT_TOP + INPUT_SPACING))
	add_remove_button()


func prepare_part(id: int, part_title: String, extent: Vector2) -> void:
	prepare(id, part_title, extent, GameTheme.PART_PANEL)
	focus_mode = Control.FOCUS_ALL
	mouse_default_cursor_shape = Control.CURSOR_MOVE


func add_dial(at: Vector2) -> void:
	var dial := DialControl.new()
	var index := dials.size()
	dial.position = at
	dial.held.connect(func() -> void: grabbed.emit(self))
	dial.turned.connect(func(towards: float) -> void: turned.emit(self, index, towards))
	dial.typed.connect(func(text: String) -> void: typed.emit(self, index, text))
	dial.settled.connect(func() -> void: settled.emit(self))
	add_child(dial)
	move_child(dial, index)
	dials.append(dial)


func hide_buttons() -> void:
	remove_button.hide()


func add_remove_button() -> void:
	remove_button.accessibility_name = "Remove %s" % title
	remove_button.tooltip_text = "Remove"
	remove_button.flat = true
	remove_button.size = Vector2(26, 26)
	remove_button.position = Vector2(size.x - 30, 4)
	remove_button.draw.connect(draw_cross)
	remove_button.pressed.connect(func() -> void: removal_requested.emit(self))
	add_child(remove_button)


func draw_cross() -> void:
	var color := Palette.FAIL if remove_button.is_hovered() else Palette.MUTED
	var arm := Vector2(4, 4)
	var center := Vector2(13, 13)
	remove_button.draw_line(center - arm, center + arm, color, 2, true)
	remove_button.draw_line(center + Vector2(-4, 4), center + Vector2(4, -4), color, 2, true)


func place(at: Vector2) -> void:
	home = within_board(at)
	position = home
	moved.emit(self)


func fit_to_board() -> void:
	position = within_board(home)


func within_board(at: Vector2) -> Vector2:
	var room: Vector2 = get_parent_control().size - size - MARGIN
	return at.min(room).max(MARGIN)


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		accept_event()
		is_grabbed = event.pressed
		grab_offset = event.position
		if event.pressed:
			move_to_front()
			grabbed.emit(self)
		else:
			settled.emit(self)
	elif event is InputEventMouseMotion and is_grabbed:
		accept_event()
		place(position + event.position - grab_offset)
	elif not has_focus():
		return
	elif event is InputEventKey and event.pressed:
		respond_to_key(event)
	elif DIRECTIONS.keys().any(func(action: StringName) -> bool: return event.is_action_released(action)):
		settled.emit(self)


func respond_to_key(event: InputEventKey) -> void:
	if event.keycode in [KEY_DELETE, KEY_BACKSPACE]:
		accept_event()
		removal_requested.emit(self)
		return
	for action: StringName in DIRECTIONS:
		if event.is_action_pressed(action, true):
			accept_event()
			place(position + DIRECTIONS[action] * KEYBOARD_STEP)
			return


func _notification(what: int) -> void:
	if what == NOTIFICATION_FOCUS_ENTER or what == NOTIFICATION_FOCUS_EXIT:
		queue_redraw()


func _draw() -> void:
	if has_focus(true):
		draw_rect(Rect2(Vector2.ZERO, size).grow(4), Palette.TEXT, false, 2, true)
