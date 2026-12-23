class_name DialControl
extends Control

signal held
signal turned(towards: float)
signal typed(text: String)
signal settled

const FIELD_PLACE := Vector2(46, 4)
const FIELD_EXTENT := Vector2(68, 32)

var knob := DialKnob.new()
var field := LineEdit.new()
var setting_text := ""


func _init() -> void:
	size = Vector2(FIELD_PLACE.x + FIELD_EXTENT.x, DialKnob.EXTENT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_knob()
	add_field()


func add_knob() -> void:
	knob.held.connect(held.emit)
	knob.turned.connect(turned.emit)
	knob.settled.connect(settled.emit)
	add_child(knob)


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


func start_typing() -> void:
	if not field.is_editing():
		field.edit()


func submit() -> void:
	var text := field.text
	if text == setting_text:
		return
	field.text = setting_text
	typed.emit(text)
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
