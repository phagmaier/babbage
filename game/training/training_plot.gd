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
const FEW_NAMES_LABEL := "500 names"
const HELD_OUT_LABEL := "held-out"
const BOTH_CURVES := "Error after each round, on the 500 names and on the held-out names"
const LEGEND_ROW := 18.0
const LEGEND_ROWS := 2
const KEY_WIDTH := 20.0
const KEY_GAP := 14.0
const SQUARE := 6.0
const MARKER_SQUARE := 11.0
const SQUARE_SPACING := 18.0
const EDGE := 2.0
const MOST_STARTS_IN_VIEW := 2.0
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
var has_held_out_names := false
var lowest_possible_error := 0.0
var held_out_errors := PackedVector2Array()
var held_out_marker := Vector2.ZERO
var highest_held_out_error := 0.0


func _init() -> void:
	clip_contents = true
	mouse_filter = Control.MOUSE_FILTER_IGNORE


func room() -> Rect2:
	var above := Vector2(0, LEGEND_ROW * LEGEND_ROWS if has_held_out_names else 0.0)
	return Rect2(MARGIN + above, size - MARGIN * 2 - above - Vector2(0, LABEL_ROOM))


func zoom_to(label: String, error_at_start: float) -> void:
	target_label = label
	start_error = error_at_start


func add_milestone(label: String, error: float) -> void:
	milestone_label = label
	milestone = error


func hold_out_names(lowest_error_in_training: float) -> void:
	has_held_out_names = true
	lowest_possible_error = lowest_error_in_training
	custom_minimum_size.y += LEGEND_ROW * LEGEND_ROWS
	accessibility_name = BOTH_CURVES


func show_held_out_errors(points: PackedVector2Array) -> void:
	held_out_errors = points
	if points.is_empty():
		return
	held_out_marker = points[-1]
	highest_held_out_error = 0.0
	for point in points:
		if point.y > highest_held_out_error:
			highest_held_out_error = point.y


func is_zoomed() -> bool:
	return start_error > target


func lowest_error() -> float:
	if has_held_out_names:
		return lowest_possible_error
	return target - (start_error - target) * ROOM_BELOW_TARGET if is_zoomed() else 0.0


func highest_error() -> float:
	if is_zoomed():
		var above_start := start_error + (start_error - target) * ROOM_ABOVE_START
		return maxf(above_start, minf(highest_held_out_error, start_error * MOST_STARTS_IN_VIEW))
	var latest := errors[-1].y if errors else 0.0
	return maxf(target * TARGETS_IN_VIEW, latest * LATEST_ERRORS_IN_VIEW)


func place_of(point: Vector2) -> Vector2:
	var inner := room()
	var place := Vector2(
		inner.position.x + point.x / maxi(rounds, 1) * inner.size.x,
		inner.end.y - inverse_lerp(lowest_error(), highest_error(), point.y) * inner.size.y
	)
	if has_held_out_names:
		place.y = maxf(place.y, inner.position.y)
	return place.clampf(-FARTHEST, FARTHEST)


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Palette.BOARD)
	var inner := room()
	draw_line(Vector2(inner.position.x, inner.end.y), inner.end, Palette.LINE, 1)
	if has_held_out_names:
		draw_error_line(target, Palette.PASS)
		draw_legend()
	else:
		draw_target()
	draw_milestone()
	draw_below_line("0", inner.position.x)
	var last_label := "round %d" % rounds
	draw_below_line(last_label, inner.end.x - width_of(last_label))
	if errors.size() < 2:
		return
	if has_held_out_names:
		draw_held_out_errors()
	draw_polyline(places_of(errors), Palette.TEXT, ERROR_WIDTH, true)
	if has_held_out_names:
		draw_square(place_of(held_out_marker), MARKER_SQUARE + EDGE * 2, Palette.BOARD)
		draw_square(place_of(held_out_marker), MARKER_SQUARE, Palette.HELD_OUT)
	draw_circle(place_of(marker), MARKER_RADIUS, Palette.TEXT, true, -1, true)


func places_of(points: PackedVector2Array) -> PackedVector2Array:
	var places := PackedVector2Array()
	for point in points:
		places.append(place_of(point))
	return places


func draw_held_out_errors() -> void:
	var places := places_of(held_out_errors)
	draw_polyline(places, Palette.HELD_OUT, LINE_WIDTH, true)
	var next_square := places[0].x
	for place in places:
		if place.x >= next_square:
			draw_square(place, SQUARE, Palette.HELD_OUT)
			next_square = place.x + SQUARE_SPACING


func draw_square(middle: Vector2, width: float, color: Color) -> void:
	draw_rect(Rect2(middle - Vector2.ONE * width / 2, Vector2.ONE * width), color)


func draw_legend() -> void:
	var trained := Vector2(MARGIN.x, MARGIN.y + LEGEND_ROW / 2)
	draw_line(trained, trained + Vector2(KEY_WIDTH, 0), Palette.TEXT, ERROR_WIDTH)
	write_beside_key(FEW_NAMES_LABEL, trained)
	var held_out := trained + Vector2(KEY_WIDTH + LABEL_GAP + width_of(FEW_NAMES_LABEL) + KEY_GAP, 0)
	draw_line(held_out, held_out + Vector2(KEY_WIDTH, 0), Palette.HELD_OUT, LINE_WIDTH)
	draw_square(held_out + Vector2(KEY_WIDTH / 2, 0), SQUARE, Palette.HELD_OUT)
	write_beside_key(HELD_OUT_LABEL, held_out)
	var to_beat := trained + Vector2(0, LEGEND_ROW)
	draw_dashed_line(to_beat, to_beat + Vector2(KEY_WIDTH, 0), Palette.PASS, LINE_WIDTH, DASH)
	write_beside_key(label_with_error(target_label, target), to_beat)


func write_beside_key(text: String, key: Vector2) -> void:
	var font := get_theme_default_font()
	var baseline := (font.get_ascent(FONT_SIZE) - font.get_descent(FONT_SIZE)) / 2
	write(text, key + Vector2(KEY_WIDTH + LABEL_GAP, baseline), Palette.TEXT)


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
