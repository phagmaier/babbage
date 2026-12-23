class_name StepCard
extends Panel

signal grabbed(card: StepCard)
signal dragged(card: StepCard, left: float)
signal dropped(card: StepCard)
signal shifted(card: StepCard, by: int)
signal removal_requested(card: StepCard)

const EXTENT := Vector2(116, 78)
const PADDING := 10.0
const TITLE_TOP := 6.0
const DESCRIPTION_TOP := 30.0
const REMOVE_PLACE := Vector2(86, 4)
const SHIFTS := {&"ui_left": -1, &"ui_right": 1}

var step: String
var title: String
var remove_button: RemoveButton
var grab_offset := 0.0
var is_grabbed := false


static func create(step_name: String) -> StepCard:
	var card := StepCard.new()
	card.step = step_name
	card.title = LoopRun.step_title(step_name)
	card.build()
	return card


func build() -> void:
	size = EXTENT
	theme_type_variation = GameTheme.PART_PANEL
	focus_mode = Control.FOCUS_ALL
	mouse_default_cursor_shape = Control.CURSOR_MOVE
	add_text(title, GameTheme.GOAL, TITLE_TOP)
	add_text(LoopRun.step_description(step), GameTheme.NODE_TITLE, DESCRIPTION_TOP)
	remove_button = RemoveButton.create(title)
	remove_button.position = REMOVE_PLACE
	remove_button.pressed.connect(func() -> void: removal_requested.emit(self))
	add_child(remove_button)


func add_text(text: String, variation: StringName, top: float) -> void:
	var label := Label.new()
	label.text = text
	label.theme_type_variation = variation
	label.autowrap_mode = TextServer.AUTOWRAP_WORD
	label.position = Vector2(PADDING, top)
	label.size.x = EXTENT.x - PADDING * 2
	add_child(label)


func show_place(place: int, count: int) -> void:
	accessibility_name = "%s, step %d of %d" % [title, place + 1, count]


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		accept_event()
		is_grabbed = event.pressed
		grab_offset = event.position.x
		if event.pressed:
			grabbed.emit(self)
		else:
			dropped.emit(self)
	elif event is InputEventMouseMotion and is_grabbed:
		accept_event()
		dragged.emit(self, position.x + event.position.x - grab_offset)
	elif event is InputEventKey and event.pressed and has_focus():
		respond_to_key(event)


func respond_to_key(event: InputEventKey) -> void:
	if event.keycode in [KEY_DELETE, KEY_BACKSPACE]:
		accept_event()
		removal_requested.emit(self)
		return
	for action: StringName in SHIFTS:
		if event.is_action_pressed(action, true):
			accept_event()
			shifted.emit(self, SHIFTS[action])
			return


func _notification(what: int) -> void:
	if what == NOTIFICATION_FOCUS_ENTER or what == NOTIFICATION_FOCUS_EXIT:
		queue_redraw()


func _draw() -> void:
	if has_focus(true):
		draw_rect(Rect2(Vector2.ZERO, size).grow(4), Palette.TEXT, false, 2, true)
