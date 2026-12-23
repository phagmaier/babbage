class_name NodeView
extends Panel

const TITLE_LEFT := 24.0
const END_EXTENT := Vector2(152, 60)
const END_PORT_TOP := 15.0
const PORT_OVERHANG := Port.EXTENT / 2

var node_id: int
var title: String
var input_ports: Array[Port] = []
var output_port: Port
var title_label := Label.new()
var value_label := Label.new()
var shows_list := false


static func create_input(id: int, node_title: String) -> NodeView:
	var view := NodeView.new()
	view.prepare_end(id, node_title, 14)
	view.add_output_port(Vector2(END_EXTENT.x - PORT_OVERHANG, END_PORT_TOP))
	return view


static func create_output(id: int, node_title: String) -> NodeView:
	var view := NodeView.new()
	view.prepare_end(id, node_title, TITLE_LEFT)
	view.add_input_port("Connect to %s" % node_title, Vector2(-PORT_OVERHANG, END_PORT_TOP))
	return view


func prepare_end(id: int, node_title: String, text_left: float) -> void:
	prepare(id, node_title, END_EXTENT, GameTheme.END_PANEL)
	title_label.position = Vector2(text_left, 6)
	value_label.position = Vector2(text_left, 26)


func prepare(id: int, node_title: String, extent: Vector2, panel: StringName) -> void:
	node_id = id
	title = node_title
	size = extent
	theme_type_variation = panel
	title_label.text = node_title
	title_label.theme_type_variation = GameTheme.NODE_TITLE
	value_label.theme_type_variation = GameTheme.NODE_VALUE
	add_child(title_label)
	add_child(value_label)


func add_input_port(port_title: String, at: Vector2) -> void:
	var port := Port.create(node_id, input_ports.size(), false, port_title)
	port.position = at
	input_ports.append(port)
	add_child(port)


func add_output_port(at: Vector2) -> void:
	output_port = Port.create(node_id, 0, true, "Take a wire from %s" % title)
	output_port.position = at
	add_child(output_port)


func ports() -> Array[Port]:
	var all := input_ports.duplicate()
	if output_port:
		all.append(output_port)
	return all


func show_value(text: String, is_known: bool, is_blame: bool, is_list: bool) -> void:
	if is_list != shows_list:
		make_room_for_list(is_list)
	value_label.text = text
	value_label.add_theme_color_override(
		&"font_color", Palette.signal_color(is_blame) if is_known else Palette.MUTED
	)
	accessibility_name = "%s, %s" % [title, text if is_known else "no value yet"]


func make_room_for_list(is_list: bool) -> void:
	shows_list = is_list
	value_label.theme_type_variation = GameTheme.NODE_LIST if is_list else GameTheme.NODE_VALUE
	value_label.autowrap_mode = TextServer.AUTOWRAP_WORD if is_list else TextServer.AUTOWRAP_OFF
	value_label.reset_size()
	if is_list:
		value_label.size.x = size.x - value_label.position.x - PORT_OVERHANG
