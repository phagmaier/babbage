class_name NodeView
extends Panel

const TITLE_LEFT := 24.0
const END_EXTENT := Vector2(152, 60)
const END_PORT_TOP := 15.0
const PORT_OVERHANG := Port.EXTENT / 2

var node_id: int
var title: String
var input_ports: Array[Port] = []
var output_ports: Array[Port] = []
var output_names: PackedStringArray
var title_label := SpokenLabel.new()
var value_labels: Array[Label] = []


static func create_input(id: int, node_title: String) -> NodeView:
	var view := NodeView.new()
	view.prepare_end(id, node_title, 14)
	view.add_output_port(node_title, Vector2(END_EXTENT.x - PORT_OVERHANG, END_PORT_TOP))
	return view


static func create_output(id: int, node_title: String) -> NodeView:
	var view := NodeView.new()
	view.prepare_end(id, node_title, TITLE_LEFT)
	view.add_input_port("Connect to %s" % node_title, Vector2(-PORT_OVERHANG, END_PORT_TOP))
	return view


func prepare_end(id: int, node_title: String, text_left: float) -> void:
	prepare(id, node_title, END_EXTENT, GameTheme.END_PANEL)
	focus_mode = Control.FOCUS_CLICK
	title_label.position = Vector2(text_left, 6)
	value_labels[0].position = Vector2(text_left, 26)


func prepare(id: int, node_title: String, extent: Vector2, panel: StringName) -> void:
	node_id = id
	title = node_title
	size = extent
	theme_type_variation = panel
	title_label.text = node_title
	title_label.theme_type_variation = GameTheme.NODE_TITLE
	add_child(title_label)
	add_value_label()


func add_value_label() -> void:
	var label := SpokenLabel.new()
	label.theme_type_variation = GameTheme.NODE_VALUE
	value_labels.append(label)
	add_child(label)


func add_input_port(port_title: String, at: Vector2) -> void:
	var port := Port.create(node_id, input_ports.size(), false, port_title)
	port.position = at
	input_ports.append(port)
	add_child(port)


func add_output_port(source_title: String, at: Vector2) -> void:
	var port := Port.create(node_id, output_ports.size(), true, "Take a wire from %s" % source_title)
	port.position = at
	output_ports.append(port)
	add_child(port)


func ports() -> Array[Port]:
	return input_ports + output_ports


func show_value(slot: int, text: String, is_known: bool, is_blame: bool, is_list: bool) -> void:
	var label := value_labels[slot]
	if is_list != (label.theme_type_variation == GameTheme.NODE_LIST):
		make_room_for_list(label, is_list)
	label.text = text
	label.add_theme_color_override(
		&"font_color", Palette.signal_color(is_blame) if is_known else Palette.MUTED
	)
	var spoken := text if is_known else "no value yet"
	label.accessibility_name = "%s %s" % [output_names[slot], spoken] if output_names else spoken
	var values := value_labels.map(func(shown: Label) -> String: return shown.accessibility_name)
	accessibility_name = "%s, %s" % [title, ", ".join(values)]


func make_room_for_list(label: Label, is_list: bool) -> void:
	label.theme_type_variation = GameTheme.NODE_LIST if is_list else GameTheme.NODE_VALUE
	label.autowrap_mode = TextServer.AUTOWRAP_WORD if is_list else TextServer.AUTOWRAP_OFF
	label.reset_size()
	if is_list:
		label.size.x = size.x - label.position.x - PORT_OVERHANG


func _notification(what: int) -> void:
	ScreenReader.report_part_in_view(self, what)
