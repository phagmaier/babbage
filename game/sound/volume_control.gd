class_name VolumeControl
extends HBoxContainer

signal settled

const MUTE := "Mute"
const UNMUTE := "Unmute"
const MUTED := "Muted"
const PERCENT := 100.0
const PERCENT_STEP := 5.0
const SLIDER_EXTENT := Vector2(160, 28)
const READING_WIDTH := 56.0
const BUTTON_WIDTH := 96.0
const GAP := 12

var sounds: Sounds
var is_dragging := false
var title := Label.new()
var slider := FocusSlider.new()
var reading := Label.new()
var mute_button := LockableButton.new()


func _ready() -> void:
	add_theme_constant_override(&"separation", GAP)
	title.text = "Volume"
	slider.accessibility_name = title.text
	slider.custom_minimum_size = SLIDER_EXTENT
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	slider.max_value = PERCENT
	slider.step = PERCENT_STEP
	slider.scrollable = false
	slider.value_changed.connect(turn)
	slider.drag_started.connect(func() -> void: is_dragging = true)
	slider.drag_ended.connect(let_go)
	reading.custom_minimum_size.x = READING_WIDTH
	reading.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	mute_button.custom_minimum_size.x = BUTTON_WIDTH
	mute_button.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	mute_button.pressed.connect(toggle_mute)
	for part: Control in [title, slider, reading, mute_button]:
		add_child(part)


func open(for_sounds: Sounds) -> void:
	sounds = for_sounds
	slider.set_value_no_signal(sounds.settings.volume * PERCENT)
	show_settings()


func turn(percent: float) -> void:
	sounds.turn_volume(percent / PERCENT)
	show_settings()
	if not is_dragging:
		settle()


func let_go(has_changed: bool) -> void:
	is_dragging = false
	if has_changed:
		settle()


func toggle_mute() -> void:
	sounds.mute(not sounds.settings.is_muted)
	show_settings()
	settle()


func settle() -> void:
	sounds.settings.save()
	sounds.play(Sounds.Effect.CONNECTED)
	settled.emit()


func show_settings() -> void:
	var is_muted := sounds.settings.is_muted
	reading.text = MUTED if is_muted else "%d%%" % roundi(sounds.settings.volume * PERCENT)
	mute_button.text = UNMUTE if is_muted else MUTE
