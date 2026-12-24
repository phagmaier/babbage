class_name WireLayer
extends Control

signal wire_chosen(target: Port)
signal background_pressed

const LINE_WIDTH := 3.0
const CLICK_REACH := 9.0
const MARK_SPACING := 44.0
const MARK_SPEED := 48.0
const MARK_RADIUS := 5.0
const DRAFT_DASH := 8.0
const SHORTEST_REACH := 50.0
const SMOOTHNESS := 2.0
const BUNDLE_WIDTH := 12.0
const BUNDLE_RIM := 2.0
const BADGE_HEIGHT := 20.0
const BADGE_PADDING := 6.0
const BADGE_FONT_SIZE := 14


class Wire:
	var path: Curve2D
	var target: Port
	var is_blame: bool
	var is_live: bool
	var list_length: int


var wires: Array[Wire] = []
var draft: Wire
var hovered_target: Port
var travelled := 0.0
var keeps_still := DisplayServer.accessibility_should_reduce_animation() == 1


static func create_wire(
	from: Vector2, to: Vector2, target: Port, blame: bool, live: bool, list_length: int
) -> Wire:
	var wire := Wire.new()
	var reach := Vector2(maxf(SHORTEST_REACH, absf(to.x - from.x) / 2), 0)
	wire.path = Curve2D.new()
	wire.path.bake_interval = SMOOTHNESS
	wire.path.add_point(from, Vector2.ZERO, reach)
	wire.path.add_point(to, -reach, Vector2.ZERO)
	wire.target = target
	wire.is_blame = blame
	wire.is_live = live
	wire.list_length = list_length
	return wire


func show_wires(new_wires: Array[Wire], new_draft: Wire) -> void:
	wires = new_wires
	draft = new_draft
	queue_redraw()


func wire_near(point: Vector2) -> Wire:
	var nearest: Wire = null
	var shortest := CLICK_REACH
	for wire in wires:
		var away := wire.path.get_closest_point(point).distance_to(point)
		if away <= shortest:
			shortest = away
			nearest = wire
	return nearest


func _process(delta: float) -> void:
	if keeps_still or not wires.any(func(wire: Wire) -> bool: return wire.is_live):
		return
	travelled = fmod(travelled + delta * MARK_SPEED, MARK_SPACING)
	queue_redraw()


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		hover(wire_near(event.position))
	elif event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		var wire := wire_near(event.position)
		if wire and not draft:
			accept_event()
			wire_chosen.emit(wire.target)
		else:
			background_pressed.emit()


func _notification(what: int) -> void:
	if what == NOTIFICATION_MOUSE_EXIT:
		hover(null)


func hover(wire: Wire) -> void:
	hovered_target = wire.target if wire and not draft else null
	mouse_default_cursor_shape = (
		Control.CURSOR_POINTING_HAND if hovered_target else Control.CURSOR_ARROW
	)
	queue_redraw()


func _draw() -> void:
	for wire in wires:
		draw_wire(wire)
	if draft:
		draw_draft()


func draw_wire(wire: Wire) -> void:
	var color := Palette.signal_color(wire.is_blame) if wire.is_live else Palette.MUTED
	if wire.target == hovered_target:
		color = Palette.FAIL
	if wire.list_length:
		draw_bundle(wire.path.get_baked_points(), color)
	else:
		draw_polyline(wire.path.get_baked_points(), color, LINE_WIDTH, true)
	if wire.is_live:
		draw_marks(wire, color)
	if wire.list_length:
		draw_badge(wire, color)


func draw_bundle(points: PackedVector2Array, color: Color) -> void:
	draw_polyline(points, color, BUNDLE_WIDTH, true)
	draw_polyline(points, Palette.BOARD, BUNDLE_WIDTH - BUNDLE_RIM * 2, true)


func draw_badge(wire: Wire, color: Color) -> void:
	var font := get_theme_default_font()
	var text := str(wire.list_length)
	var text_width := font.get_string_size(
		text, HORIZONTAL_ALIGNMENT_LEFT, -1, BADGE_FONT_SIZE
	).x
	var extent := Vector2(maxf(BADGE_HEIGHT, text_width + BADGE_PADDING * 2), BADGE_HEIGHT)
	var middle := wire.path.sample_baked(wire.path.get_baked_length() / 2)
	var badge := Rect2(middle - extent / 2, extent)
	draw_rect(badge, color)
	draw_rect(badge.grow(-BUNDLE_RIM), Palette.INK)
	var ascent := font.get_ascent(BADGE_FONT_SIZE)
	var baseline := (extent.y + ascent - font.get_descent(BADGE_FONT_SIZE)) / 2
	draw_string(
		font,
		badge.position + Vector2((extent.x - text_width) / 2, baseline),
		text,
		HORIZONTAL_ALIGNMENT_LEFT,
		-1,
		BADGE_FONT_SIZE,
		Palette.TEXT
	)


func draw_marks(wire: Wire, color: Color) -> void:
	var offset := travelled
	while offset < wire.path.get_baked_length():
		draw_mark(wire.path.sample_baked(offset), wire.is_blame, color)
		offset += MARK_SPACING


func draw_mark(at: Vector2, is_blame: bool, color: Color) -> void:
	if is_blame:
		draw_colored_polygon(Shapes.diamond(at, MARK_RADIUS * 1.5), color)
	else:
		draw_circle(at, MARK_RADIUS, color, true, -1, true)


func draw_draft() -> void:
	var color := Palette.signal_color(draft.is_blame) if draft.is_live else Palette.MUTED
	var width := BUNDLE_WIDTH if draft.list_length else LINE_WIDTH
	var length := draft.path.get_baked_length()
	var offset := 0.0
	while offset < length:
		var dash_end := minf(offset + DRAFT_DASH, length)
		draw_line(
			draft.path.sample_baked(offset), draft.path.sample_baked(dash_end), color, width, true
		)
		offset += DRAFT_DASH * 2
	if draft.list_length:
		draw_badge(draft, color)
