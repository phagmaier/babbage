class_name WireCounts
extends Control

const HEIGHT := 20.0
const PADDING := 6.0
const RIM := 2.0
const GAP_ABOVE_DOTS := 2.0
const FONT_SIZE := 14

var wires: Array[WireLayer.Wire] = []
var hovered_target: Port


func show_counts(new_wires: Array[WireLayer.Wire], new_hovered_target: Port) -> void:
	wires = new_wires
	hovered_target = new_hovered_target
	queue_redraw()


func _draw() -> void:
	for wire in wires:
		if wire.list_length:
			draw_count(wire)


func draw_count(wire: WireLayer.Wire) -> void:
	var text := str(wire.list_length)
	var font := get_theme_default_font()
	var text_width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
	var frame := frame_on(wire.path, Vector2(maxf(HEIGHT, text_width + PADDING * 2), HEIGHT))
	draw_rect(frame, wire.color(hovered_target))
	draw_rect(frame.grow(-RIM), Palette.INK)
	var baseline := (HEIGHT + font.get_ascent(FONT_SIZE) - font.get_descent(FONT_SIZE)) / 2
	var start := frame.position + Vector2((frame.size.x - text_width) / 2, baseline)
	draw_string(font, start, text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, Palette.TEXT)


static func frame_on(path: Curve2D, extent: Vector2) -> Rect2:
	var middle := path.sample_baked(path.get_baked_length() / 2)
	var dots: Array[Vector2] = [path.get_point_position(0), path.get_point_position(1)]
	var clearance := extent / 2 + Vector2.ONE * (Port.MARK_RADIUS + GAP_ABOVE_DOTS)
	var covers_dot := func(dot: Vector2) -> bool:
		var distance := (middle - dot).abs()
		return distance.x < clearance.x and distance.y < clearance.y
	if dots.any(covers_dot):
		middle.y = minf(dots[0].y, dots[1].y) - clearance.y
	return Rect2(middle - extent / 2, extent)
