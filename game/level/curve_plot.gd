class_name CurvePlot
extends Control

const MARGIN := Vector2(16, 12)
const LABEL_ROOM := 20.0
const FONT_SIZE := 14
const CURVE_WIDTH := 3.0
const LINE_WIDTH := 2.0
const STEP_RADIUS := 4.0
const MARKER_RADIUS := 7.0
const MARKER_WIDTH := 3.0
const FARTHEST := 10000.0
const STEP_LINE := Color(Palette.FORWARD, 0.6)

var curve := PackedVector2Array()
var marker := Vector2.ZERO
var slope_line := PackedVector2Array()
var steps := PackedVector2Array()


func _init() -> void:
	clip_contents = true
	mouse_filter = Control.MOUSE_FILTER_IGNORE


func room() -> Rect2:
	return Rect2(MARGIN, size - MARGIN * 2 - Vector2(0, LABEL_ROOM))


func highest_error() -> float:
	return maxf(curve[0].y, curve[-1].y)


func place_of(point: Vector2) -> Vector2:
	var inner := room()
	var limit := Board.dial_limit()
	var across := inverse_lerp(-limit, limit, point.x)
	var up := point.y / highest_error()
	var place := Vector2(
		inner.position.x + across * inner.size.x, inner.end.y - up * inner.size.y
	)
	return place.clampf(-FARTHEST, FARTHEST)


func places_of(points: PackedVector2Array) -> PackedVector2Array:
	var places := PackedVector2Array()
	for point in points:
		places.append(place_of(point))
	return places


func _draw() -> void:
	if curve.is_empty():
		return
	draw_rect(Rect2(Vector2.ZERO, size), Palette.BOARD)
	draw_scale()
	draw_polyline(places_of(curve), Palette.PART_EDGE, CURVE_WIDTH, true)
	if slope_line:
		draw_polyline(places_of(slope_line), Palette.FORWARD, LINE_WIDTH, true)
	if steps.size() > 1:
		var landings := places_of(steps)
		for step in range(1, landings.size()):
			draw_line(landings[step - 1], landings[step], STEP_LINE, LINE_WIDTH, true)
		for landing in landings.slice(1):
			draw_circle(landing, STEP_RADIUS, Palette.FORWARD, true, -1, true)
	draw_circle(place_of(marker), MARKER_RADIUS, Palette.TEXT, false, MARKER_WIDTH, true)


func draw_scale() -> void:
	var inner := room()
	draw_line(Vector2(inner.position.x, inner.end.y), inner.end, Palette.LINE, 1)
	var font := get_theme_default_font()
	var limit := Board.dial_limit()
	var baseline := size.y - LABEL_ROOM / 2 + FONT_SIZE / 4.0
	for setting: float in [-limit, 0.0, limit]:
		var text := ("%d" % setting).replace("-", "−")
		var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		var middle := place_of(Vector2(setting, 0)).x
		var left := clampf(middle - width / 2, 2, size.x - width - 2)
		draw_string(
			font, Vector2(left, baseline), text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, Palette.MUTED
		)
