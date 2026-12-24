class_name MixMapView
extends Picture

const LABEL_ROOM := 24.0
const SIDE_ROOM := 10.0
const HEIGHT_OF_SIDE := sqrt(3.0) / 2
const FONT_SIZE := 14
const TEXT_EDGE := 8.0
const LEGEND_ROW := 20.0
const LEGEND_GAP := 14.0
const MARK_RADIUS := 4.0
const MARK_RIM := 2.0
const SHOWN_RADIUS := 9.0
const LINE_WIDTH := 3.0
const LOW := Palette.INK
const HIGH_STRENGTH := 0.6

var level: Level
var spots: PackedVector3Array
var triangles: PackedInt32Array
var guesses := PackedFloat64Array()
var line := PackedVector3Array()
var right_side := ""
var shown_case := 0


func _init() -> void:
	clip_contents = true
	mouse_filter = Control.MOUSE_FILTER_IGNORE


func open(new_level: Level) -> void:
	level = new_level
	spots = Level.map_spots()
	triangles = Level.map_triangles()


func show_machine(board: Board, new_shown_case: int) -> void:
	shown_case = new_shown_case
	guesses = level.map_guesses(board)
	line = Level.map_line(guesses)
	right_side = level.right_side_text(board)
	accessibility_name = "Map of %d cases. %s" % [level.case_count(), right_side]
	queue_redraw()


func corners() -> PackedVector2Array:
	var side := minf((size.y - LABEL_ROOM * 2) / HEIGHT_OF_SIDE, size.x - SIDE_ROOM * 2)
	var middle := size.x / 2
	var bottom := LABEL_ROOM + side * HEIGHT_OF_SIDE
	return [
		Vector2(middle - side / 2, bottom),
		Vector2(middle, LABEL_ROOM),
		Vector2(middle + side / 2, bottom),
	]


func place_of(mix: Vector3) -> Vector2:
	var ends := corners()
	return ends[0] * mix.x + ends[1] * mix.y + ends[2] * mix.z


func places_of(mixes: PackedVector3Array) -> PackedVector2Array:
	var places := PackedVector2Array()
	for mix in mixes:
		places.append(place_of(mix))
	return places


func _draw() -> void:
	if level == null:
		return
	draw_rect(Rect2(Vector2.ZERO, size), Palette.BOARD)
	draw_guesses()
	var ends := corners()
	draw_polyline([ends[0], ends[1], ends[2], ends[0]], Palette.PART_EDGE, 1, true)
	draw_line_between_kinds()
	for case_index in level.case_count():
		draw_mark(place_of(level.mix_in_case(case_index)), level.is_first_kind(case_index))
	draw_circle(
		place_of(level.mix_in_case(shown_case)), SHOWN_RADIUS, Palette.TEXT, false, MARK_RIM, true
	)
	draw_names()


func draw_guesses() -> void:
	if guesses.is_empty():
		return
	var high := LOW.lerp(Palette.FORWARD, HIGH_STRENGTH)
	var colors := PackedColorArray()
	for guess in guesses:
		colors.append(LOW.lerp(high, clampf(guess, 0, 1) if is_finite(guess) else 0.0))
	RenderingServer.canvas_item_add_triangle_array(
		get_canvas_item(), triangles, places_of(spots), colors
	)


func draw_line_between_kinds() -> void:
	if line.is_empty():
		return
	var places := places_of(line)
	draw_multiline(places, Palette.TEXT, LINE_WIDTH)
	for joint in places:
		draw_circle(joint, LINE_WIDTH / 2, Palette.TEXT, true, -1, true)


func draw_mark(at: Vector2, is_first_kind: bool) -> void:
	if not is_first_kind:
		draw_circle(at, MARK_RADIUS + MARK_RIM, LOW, true, -1, true)
		draw_circle(at, MARK_RADIUS, Palette.TEXT, true, -1, true)
		return
	for stroke: Array in [[LOW, MARK_RIM * 3], [Palette.TEXT, MARK_RIM]]:
		for slant: Vector2 in [Vector2(1, 1), Vector2(1, -1)]:
			draw_line(at - slant * MARK_RADIUS, at + slant * MARK_RADIUS, stroke[0], stroke[1], true)


func draw_names() -> void:
	var ends := corners()
	var names := level.map_corners()
	var below := ends[0].y + FONT_SIZE + MARK_RADIUS
	write(names[0], Vector2(maxf(ends[0].x - width_of(names[0]) / 2, TEXT_EDGE), below), Palette.MUTED)
	write(names[1], Vector2(ends[1].x - width_of(names[1]) / 2, LABEL_ROOM - TEXT_EDGE), Palette.MUTED)
	var right_edge := size.x - TEXT_EDGE - width_of(names[2])
	write(names[2], Vector2(minf(ends[2].x - width_of(names[2]) / 2, right_edge), below), Palette.MUTED)
	var kinds := level.map_kinds()
	for row in kinds.size():
		var kind := kinds.size() - 1 - row
		var baseline := LABEL_ROOM - TEXT_EDGE + row * LEGEND_ROW
		draw_mark(Vector2(TEXT_EDGE + MARK_RADIUS, baseline - MARK_RADIUS - 1), kind == 0)
		write(kinds[kind], Vector2(TEXT_EDGE + LEGEND_GAP, baseline), Palette.MUTED)
	write(
		right_side,
		Vector2(size.x - TEXT_EDGE - width_of(right_side), LABEL_ROOM - TEXT_EDGE + LEGEND_ROW),
		Palette.TEXT
	)


func write(text: String, at: Vector2, color: Color) -> void:
	draw_string(get_theme_default_font(), at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, color)


func width_of(text: String) -> float:
	var font := get_theme_default_font()
	return font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
