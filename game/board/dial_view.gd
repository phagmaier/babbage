class_name DialView
extends PartView

signal turned(dial: DialView, towards: float)
signal typed(dial: DialView, text: String)

const DIAL_TITLE_LEFT := 14.0
const KNOB_PLACE := Vector2(10, 37)
const FIELD_PLACE := Vector2(56, 41)
const FIELD_EXTENT := Vector2(68, 32)

var knob := DialKnob.new()
var field := LineEdit.new()
var setting_text := ""


static func create_dial(id: int, part_title: String) -> DialView:
	var view := DialView.new()
	view.build(id, part_title, 0)
	view.title_label.position.x = DIAL_TITLE_LEFT
	view.value_label.hide()
	view.add_field()
	view.add_knob()
	return view


func add_knob() -> void:
	knob.position = KNOB_PLACE
	knob.held.connect(func() -> void: grabbed.emit(self))
	knob.turned.connect(func(towards: float) -> void: turned.emit(self, towards))
	knob.settled.connect(func() -> void: settled.emit(self))
	add_child(knob)
	move_child(knob, 0)


func add_field() -> void:
	field.theme_type_variation = GameTheme.DIAL_FIELD
	field.position = FIELD_PLACE
	field.size = FIELD_EXTENT
	field.accessibility_name = "Type a number for this dial"
	field.context_menu_enabled = false
	field.select_all_on_focus = true
	field.keep_editing_on_text_submit = true
	field.focus_entered.connect(start_typing)
	field.focus_exited.connect(submit)
	field.text_submitted.connect(func(_text: String) -> void: submit())
	field.gui_input.connect(cancel_typing)
	add_child(field)
	move_child(field, 0)


func start_typing() -> void:
	if not field.is_editing():
		field.edit()


func submit() -> void:
	var text := field.text
	if text == setting_text:
		return
	field.text = setting_text
	typed.emit(self, text)
	field.select_all()


func cancel_typing(event: InputEvent) -> void:
	if event.is_action_pressed(&"ui_cancel") and field.text != setting_text:
		field.accept_event()
		field.text = setting_text
		field.select_all()


func show_setting(setting: float, text: String) -> void:
	knob.show_setting(setting, text)
	var is_untouched := field.text == setting_text
	setting_text = text
	if is_untouched:
		field.text = text
