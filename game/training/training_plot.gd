class_name TrainingPlot
extends Control

const MARGIN := Vector2(16, 12)
const LABEL_ROOM := 20.0
const LABEL_GAP := 4.0
const FONT_SIZE := 14
const ERROR_WIDTH := 3.0
const LINE_WIDTH := 2.0
const DASH := 6.0
const MARKER_RADIUS := 6.0
const TARGET_LABEL := "to beat"
const COUNT_TABLE_LABEL := "count table"
const ONE_LETTER_LABEL := "one letter"
const ROOM_BELOW_TARGET := 0.35
const ROOM_ABOVE_START := 0.1
const TARGETS_IN_VIEW := 4.0
const LATEST_ERRORS_IN_VIEW := 2.0
const FARTHEST := 10000.0

var errors := PackedVector2Array()
var marker := Vector2.ZERO
var target := 0.0
var rounds := 0
var target_label := TARGET_LABEL
var start_error := 0.0
var milestone := 0.0
var milestone_label := ""


func _init() -> void:
	clip_contents = true
	mouse_filter = Control.MOUSE_FILTER_IGNORE


func room() -> Rect2:
	return Rect2(MARGIN, size - MARGIN * 2 - Vector2(0, LABEL_ROOM))


func zoom_to(label: String, error_at_start: float) -> void:
	target_label = label
	start_error = error_at_start


func add_milestone(label: String, error: float) -> void:
	milestone_label = label
	milestone = error


func is_zoomed() -> bool:
	return start_error > target


func lowest_error() -> float:
	return target - (start_error - target) * ROOM_BELOW_TARGET if is_zoomed() else 0.0


func highest_error() -> float:
	if is_zoomed():
		return start_error + (start_error - target) * ROOM_ABOVE_START
	var latest := errors[-1].y if errors else 0.0
	return maxf(target * TARGETS_IN_VIEW, latest * LATEST_ERRORS_IN_VIEW)


func place_of(point: Vector2) -> Vector2:
	var inner := room()
	var place := Vector2(
		inner.position.x + point.x / maxi(rounds, 1) * inner.size.x,
		inner.end.y - inverse_lerp(lowest_error(), highest_error(), point.y) * inner.size.y
	)
	return place.clampf(-FARTHEST, FARTHEST)


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Palette.BOARD)
	var inner := room()
	draw_line(Vector2(inner.position.x, inner.end.y), inner.end, Palette.LINE, 1)
	draw_target()
	draw_milestone()
	draw_below_line("0", inner.position.x)
	var last_label := "round %d" % rounds
	draw_below_line(last_label, inner.end.x - width_of(last_label))
	if errors.size() < 2:
		return
	var places := PackedVector2Array()
	for point in errors:
		places.append(place_of(point))
	draw_polyline(places, Palette.TEXT, ERROR_WIDTH, true)
	draw_circle(place_of(marker), MARKER_RADIUS, Palette.TEXT, true, -1, true)


func draw_target() -> void:
	var inner := room()
	var height := draw_error_line(target, Palette.PASS)
	var baseline := height + LABEL_GAP + get_theme_default_font().get_ascent(FONT_SIZE)
	if baseline < inner.end.y:
		var label := label_with_error(target_label, target) if is_zoomed() else target_label
		write(label, Vector2(inner.position.x, baseline), Palette.PASS)


func draw_milestone() -> void:
	if not milestone_label:
		return
	var label := label_with_error(milestone_label, milestone)
	var height := draw_error_line(milestone, Palette.FORWARD)
	write(label, Vector2(room().end.x - width_of(label), height - LABEL_GAP), Palette.FORWARD)


func label_with_error(label: String, error: float) -> String:
	return "%s %.2f" % [label, error]


func draw_error_line(error: float, color: Color) -> float:
	var inner := room()
	var height := place_of(Vector2(0, error)).y
	draw_dashed_line(
		Vector2(inner.position.x, height), Vector2(inner.end.x, height), color, LINE_WIDTH, DASH
	)
	return height


func draw_below_line(text: String, left: float) -> void:
	write(text, Vector2(left, size.y - LABEL_ROOM / 2 + FONT_SIZE / 4.0), Palette.MUTED)


func write(text: String, at: Vector2, color: Color) -> void:
	draw_string(
		get_theme_default_font(), at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, color
	)


func width_of(text: String) -> float:
	var font := get_theme_default_font()
	return font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
