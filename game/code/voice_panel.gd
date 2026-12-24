class_name VoicePanel
extends VBoxContainer

signal temperature_settled(temperature: float)

const TEMPERATURE_STEP := 0.1
const NEW_HEADING := "New to Babbage: %d of %d"
const KNOWN_HEADING := "Among the names it trained on: %d of %d"
const NO_NAMES := "–"

var voice: Voice
var speech: Speech
var seed_of_names := randi()
var is_dragging := false

@onready var trouble: Label = %VoiceTrouble
@onready var controls: VBoxContainer = %VoiceControls
@onready var slider: HSlider = %Temperature
@onready var reading: Label = %TemperatureReading
@onready var new_heading: Label = %NewHeading
@onready var new_names: Label = %NewNames
@onready var known_heading: Label = %KnownHeading
@onready var known_names: Label = %KnownNames
@onready var other_names: Button = %OtherNames


func _ready() -> void:
	set_process(false)
	slider.min_value = Voice.lowest_temperature()
	slider.max_value = Voice.highest_temperature()
	slider.step = TEMPERATURE_STEP
	slider.value_changed.connect(turn_temperature)
	slider.drag_started.connect(func() -> void: is_dragging = true)
	slider.drag_ended.connect(let_go)
	slider.draw.connect(draw_focus)
	other_names.pressed.connect(say_other_names)


func open(new_voice: Voice, temperature: float) -> void:
	voice = new_voice
	trouble.text = voice.refusal
	trouble.visible = not voice.refusal.is_empty()
	controls.visible = voice.refusal.is_empty()
	slider.set_value_no_signal(temperature)
	speak()


func turn_temperature(_temperature: float) -> void:
	speak()
	if not is_dragging:
		temperature_settled.emit(slider.value)


func let_go(has_changed: bool) -> void:
	is_dragging = false
	if has_changed:
		temperature_settled.emit(slider.value)


func say_other_names() -> void:
	seed_of_names = randi()
	speak()


func speak() -> void:
	reading.text = "%.1f" % slider.value
	speech = voice.sample(slider.value, seed_of_names)
	set_process(speech != null)
	if speech:
		advance()


func _process(_delta: float) -> void:
	advance()


func advance() -> void:
	speech.advance()
	if speech.is_over():
		set_process(false)
		show_names()


func show_names() -> void:
	trouble.text = speech.trouble()
	trouble.visible = not trouble.text.is_empty()
	show_group(new_heading, NEW_HEADING, new_names, true)
	show_group(known_heading, KNOWN_HEADING, known_names, false)


func show_group(heading: Label, heading_text: String, names: Label, is_new: bool) -> void:
	var texts := PackedStringArray()
	var said := 0
	var in_group := 0
	var all_names := speech.names()
	for place in all_names.size():
		var times := speech.times(place)
		said += times
		if speech.is_new(place) == is_new:
			in_group += times
			texts.append(all_names[place] if times == 1 else "%s ×%d" % [all_names[place], times])
	heading.text = heading_text % [in_group, said]
	names.text = ", ".join(texts) if texts else NO_NAMES


func draw_focus() -> void:
	if slider.has_focus(true):
		slider.draw_rect(Rect2(Vector2.ZERO, slider.size).grow(2), Palette.TEXT, false, 2)
