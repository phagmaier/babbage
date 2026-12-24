class_name LayerView
extends PartView

const ROW_NAMES: Array[String] = ["clue 1", "clue 2", "clue 3", "start"]
const LAYER_TITLE_LEFT := 14.0
const NAMES_LEFT := 24.0
const COLUMNS_LEFT := 74.0
const COLUMN := 72.0
const HEADINGS_TOP := 30.0
const HEADING_HEIGHT := 18.0
const ROW := 34.0
const RIGHT_ROOM := 20.0
const BOTTOM_ROOM := 4.0
const VALUE_LEFT := 60.0
const REMOVE_ROOM := 34.0


static func create_layer(board: Board, id: int) -> LayerView:
	var view := LayerView.new()
	var neurons := board.neurons_side_by_side(id)
	var rows_top := HEADINGS_TOP + HEADING_HEIGHT
	var extent := Vector2(
		COLUMNS_LEFT + neurons * COLUMN + RIGHT_ROOM, rows_top + ROW_NAMES.size() * ROW + BOTTOM_ROOM
	)
	view.prepare_part(id, board.title_of(id), extent)
	view.title_label.position = Vector2(LAYER_TITLE_LEFT, 8)
	view.value_labels[0].horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	view.value_labels[0].position = Vector2(VALUE_LEFT, 8)
	for neuron in neurons:
		view.add_name(
			"neuron %d" % (neuron + 1), Rect2(COLUMNS_LEFT + neuron * COLUMN, HEADINGS_TOP, COLUMN, HEADING_HEIGHT)
		)
	for row in ROW_NAMES.size():
		view.add_name(ROW_NAMES[row], Rect2(NAMES_LEFT, rows_top + row * ROW, COLUMNS_LEFT, ROW))
	var dial_names := board.dial_names(id)
	for dial in dial_names.size():
		@warning_ignore("integer_division")
		var row := dial / neurons
		view.add_dial(Vector2(COLUMNS_LEFT + dial % neurons * COLUMN, rows_top + row * ROW + (ROW - DialKnob.EXTENT) / 2))
		view.dials[dial].hide_knob()
		view.dials[dial].field.accessibility_name = "Type a number for %s" % dial_names[dial]
	var middle := rows_top + ROW_NAMES.size() * ROW / 2 - PORT_OVERHANG
	view.add_input_port("clues input of %s" % view.title, Vector2(-PORT_OVERHANG, middle))
	view.add_output_port(view.title, Vector2(extent.x - PORT_OVERHANG, middle))
	view.add_remove_button()
	return view


func add_name(text: String, room: Rect2) -> void:
	var label := SpokenLabel.new()
	label.text = text
	label.theme_type_variation = GameTheme.NODE_TITLE
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.position = room.position
	label.size = room.size
	add_child(label)


func make_room_for_list(label: Label, is_list: bool) -> void:
	super(label, is_list)
	label.autowrap_mode = TextServer.AUTOWRAP_OFF
	label.size = Vector2(size.x - VALUE_LEFT - REMOVE_ROOM, HEADING_HEIGHT)
