class_name DialControl
extends Control

signal held
signal turned(towards: float)
signal typed(text: String)
signal settled

const FIELD_PLACE := Vector2(46, 4)
const FIELD_EXTENT := Vector2(68, 32)

var knob := DialKnob.new()
var field := NumberField.new()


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
	field.position = FIELD_PLACE
	field.size = FIELD_EXTENT
	field.accessibility_name = "Type a number for this dial"
	field.typed.connect(typed.emit)
	add_child(field)


func hide_knob() -> void:
	knob.hide()
	field.position.x = 0
	size.x = FIELD_EXTENT.x


func let_go() -> void:
	knob.let_go()


func show_setting(setting: float, text: String) -> void:
	knob.show_setting(setting)
	knob.accessibility_name = "Turn this dial, now at %s" % text
	field.show_text(text)
