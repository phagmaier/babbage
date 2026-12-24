class_name WideLayerView
extends PartView

const TITLE_PLACE := Vector2(14, 8)
const PICTURE_PLACE := Vector2(22, 36)
const WIDEST_PICTURE := 128
const LARGEST_DOT := 4
const VALUE_EXTENT := Vector2(60, 60)
const VALUE_GAP := 6.0
const VALUE_RISE := 20.0
const RIGHT_EDGE := 12.0
const COUNT_GAP := 12.0
const COUNT_ROOM := 32.0

var picture := DialPicture.new()


static func create_wide_layer(board: Board, id: int) -> WideLayerView:
	var view := WideLayerView.new()
	var picture_box := Rect2(PICTURE_PLACE, picture_extent(board, id))
	var values_left := picture_box.end.x + VALUE_GAP
	var extent := Vector2(
		values_left + VALUE_EXTENT.x + RIGHT_EDGE, picture_box.end.y + COUNT_GAP + COUNT_ROOM
	)
	view.prepare_part(id, board.title_of(id), extent)
	view.title_label.position = TITLE_PLACE
	view.picture.position = picture_box.position
	view.picture.size = picture_box.size
	view.add_child(view.picture)
	view.add_dial_count(board.dial_count_text(id), Vector2(PICTURE_PLACE.x, picture_box.end.y + COUNT_GAP))
	var middle := picture_box.get_center().y
	view.value_labels[0].position = Vector2(values_left, middle - VALUE_RISE)
	view.add_input_port("clues input of %s" % view.title, Vector2(-PORT_OVERHANG, middle - PORT_OVERHANG))
	view.add_output_port(view.title, Vector2(extent.x - PORT_OVERHANG, middle - PORT_OVERHANG))
	view.add_remove_button()
	return view


static func picture_extent(board: Board, id: int) -> Vector2:
	var neurons := board.neurons_side_by_side(id)
	@warning_ignore("integer_division")
	var rows := board.dial_count(id) / neurons
	@warning_ignore("integer_division")
	var dot := mini(LARGEST_DOT, WIDEST_PICTURE / neurons)
	if rows * dot > WIDEST_PICTURE:
		return Vector2(neurons * dot, rows)
	return Vector2(neurons, rows) * dot


func add_dial_count(count: String, at: Vector2) -> void:
	var label := SpokenLabel.new()
	label.text = "%s dials" % count
	label.theme_type_variation = GameTheme.NODE_TITLE
	label.position = at
	add_child(label)


func make_room_for_list(label: Label, is_list: bool) -> void:
	super(label, is_list)
	label.size = VALUE_EXTENT


func show_dials(board: Board) -> void:
	picture.show_shades(board.dial_shades(node_id), board.neurons_side_by_side(node_id))
