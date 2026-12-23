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


class Wire:
	var path: Curve2D
	var target: Port
	var is_blame: bool
	var is_live: bool


var wires: Array[Wire] = []
var draft: Wire
var hovered_target: Port
var travelled := 0.0
var keeps_still := DisplayServer.accessibility_should_reduce_animation() == 1


static func create_wire(from: Vector2, to: Vector2, target: Port, blame: bool, live: bool) -> Wire:
	var wire := Wire.new()
	var reach := Vector2(maxf(SHORTEST_REACH, absf(to.x - from.x) / 2), 0)
	wire.path = Curve2D.new()
	wire.path.add_point(from, Vector2.ZERO, reach)
	wire.path.add_point(to, -reach, Vector2.ZERO)
	wire.target = target
	wire.is_blame = blame
	wire.is_live = live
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
		accept_event()
		var wire := wire_near(event.position)
		if wire and not draft:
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
	draw_polyline(wire.path.get_baked_points(), color, LINE_WIDTH, true)
	if not wire.is_live:
		return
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
	var length := draft.path.get_baked_length()
	var offset := 0.0
	while offset < length:
		var dash_end := minf(offset + DRAFT_DASH, length)
		draw_line(
			draft.path.sample_baked(offset), draft.path.sample_baked(dash_end), color, LINE_WIDTH, true
		)
		offset += DRAFT_DASH * 2
