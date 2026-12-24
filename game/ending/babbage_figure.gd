class_name BabbageFigure
extends Control

const EXTENT := Vector2(320, 340)
const CABINET := Rect2(10, 30, 300, 280)
const FOOT_EXTENT := Vector2(44, 18)
const FOOT_INSET := 36.0
const LAMP_RADIUS := 22.0
const LAMP_HEIGHT := 84.0
const LAMP_SPREAD := 56.0
const SPEAKER := Rect2(105, 128, 110, 44)
const SLAT_COUNT := 4
const LOUDEST := 6.0
const SILENT := "Babbage, a machine with two lamps, a silent speaker, and your dials"
const ASLEEP := "Babbage, a machine with two dark lamps, a silent speaker, and no dials yet"
const SPEAKING := "Babbage, a machine with two lamps, a speaker, and your dials"
const DIALS := Rect2(24, 196, 272, 96)
const DIAL_GAP := 16
const MOST_LARGE_DIALS := 10
const SMALL_DIAL_GAP := 5
const SMALL_DIAL_SCALE := 0.75
const MOST_DIALS := 16
const WAKING_SECONDS := 2.4

var settings := PackedFloat64Array()
var knobs: Array[DialKnob] = []
var wakefulness := 0.0
var loudness := 0.0
var is_speaker_lit := false
var outline := 3
var has_voice := false:
	set(has_it):
		has_voice = has_it
		accessibility_name = SPEAKING if has_it else SILENT
var dial_rows := HFlowContainer.new()


func _init() -> void:
	custom_minimum_size = EXTENT
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	accessibility_name = SILENT
	dial_rows.position = DIALS.position
	dial_rows.alignment = FlowContainer.ALIGNMENT_CENTER
	make_dials_fit(DIAL_GAP, 1)
	dial_rows.mouse_behavior_recursive = Control.MOUSE_BEHAVIOR_DISABLED
	dial_rows.focus_behavior_recursive = Control.FOCUS_BEHAVIOR_DISABLED
	add_child(dial_rows)


func make_dials_fit(gap: int, shrink: float) -> void:
	dial_rows.scale = Vector2(shrink, shrink)
	dial_rows.size = DIALS.size / shrink
	dial_rows.add_theme_constant_override(&"h_separation", gap)
	dial_rows.add_theme_constant_override(&"v_separation", gap)


func sleep() -> void:
	accessibility_name = ASLEEP


func stand_awake(solved_dials: PackedFloat64Array, can_speak: bool) -> void:
	has_voice = can_speak
	is_speaker_lit = can_speak
	take_dials(solved_dials)
	show_wakefulness(1.0)


func wake(solved_dials: PackedFloat64Array) -> void:
	take_dials(solved_dials)
	var waking := create_tween()
	waking.set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_IN_OUT)
	waking.tween_method(show_wakefulness, 0.0, 1.0, WAKING_SECONDS)


func take_dials(solved_dials: PackedFloat64Array) -> void:
	settings = solved_dials.slice(0, MOST_DIALS)
	if settings.size() > MOST_LARGE_DIALS:
		make_dials_fit(SMALL_DIAL_GAP, SMALL_DIAL_SCALE)
	for setting in settings:
		var knob := DialKnob.new()
		dial_rows.add_child(knob)
		knobs.append(knob)


func show_wakefulness(amount: float) -> void:
	wakefulness = amount
	for index in knobs.size():
		knobs[index].show_setting(settings[index] * amount, "%.2f" % settings[index])
	queue_redraw()


func say(letter: int) -> void:
	loudness = LOUDEST * (0.4 + 0.6 * (letter % 7) / 6.0)
	queue_redraw()


func fall_silent() -> void:
	loudness = 0.0
	queue_redraw()


func _draw() -> void:
	draw_feet()
	draw_style_box(GameTheme.box(Palette.PANEL, Palette.PART_EDGE, outline), CABINET)
	draw_lamps()
	draw_speaker()


func draw_feet() -> void:
	var foot := GameTheme.box(Palette.LINE, Palette.PART_EDGE, 2)
	var top := CABINET.end.y - FOOT_EXTENT.y / 2
	for left: float in [
		CABINET.position.x + FOOT_INSET, CABINET.end.x - FOOT_INSET - FOOT_EXTENT.x
	]:
		draw_style_box(foot, Rect2(Vector2(left, top), FOOT_EXTENT))


func draw_lamps() -> void:
	for side: float in [-1, 1]:
		var center := Vector2(EXTENT.x / 2 + side * LAMP_SPREAD, LAMP_HEIGHT)
		draw_circle(center, LAMP_RADIUS, Palette.INK.lerp(Palette.TEXT, wakefulness), true, -1, true)
		draw_circle(center, LAMP_RADIUS, Palette.PART_EDGE, false, outline, true)


func draw_speaker() -> void:
	draw_style_box(GameTheme.box(Palette.INK, Palette.PART_EDGE, 2), SPEAKER)
	for slat in SLAT_COUNT:
		var height := SPEAKER.position.y + SPEAKER.size.y * (slat + 1) / (SLAT_COUNT + 1)
		var reach := loudness if slat % 2 == 0 else -loudness
		draw_line(
			Vector2(SPEAKER.position.x + 12 + reach, height),
			Vector2(SPEAKER.end.x - 12 + reach, height),
			Palette.FORWARD if loudness > 0 or is_speaker_lit else Palette.LINE,
			outline
		)
