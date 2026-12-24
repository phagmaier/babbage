class_name LetterLayerView
extends PartView

const LETTER_LAYER_EXTENT := Vector2(208, 192)
const LETTER_LAYER_TITLE_LEFT := 14.0
const PICTURE := Rect2(22, 36, 108, 112)
const VALUE := Rect2(136, 72, 60, 60)
const COUNT_PLACE := Vector2(22, 160)

var picture := DialPicture.new()


static func create_letter_layer(board: Board, id: int) -> LetterLayerView:
	var view := LetterLayerView.new()
	view.prepare_part(id, board.title_of(id), LETTER_LAYER_EXTENT)
	view.title_label.position = Vector2(LETTER_LAYER_TITLE_LEFT, 8)
	view.picture.position = PICTURE.position
	view.picture.size = PICTURE.size
	view.add_child(view.picture)
	view.add_dial_count(board.dial_count(id))
	view.value_labels[0].position = VALUE.position
	var middle := PICTURE.get_center().y - PORT_OVERHANG
	view.add_input_port("clues input of %s" % view.title, Vector2(-PORT_OVERHANG, middle))
	view.add_output_port(view.title, Vector2(LETTER_LAYER_EXTENT.x - PORT_OVERHANG, middle))
	view.add_remove_button()
	return view


func add_dial_count(count: int) -> void:
	var label := Label.new()
	label.text = "%d dials" % count
	label.theme_type_variation = GameTheme.NODE_TITLE
	label.position = COUNT_PLACE
	add_child(label)


func make_room_for_list(label: Label, is_list: bool) -> void:
	super(label, is_list)
	label.size = VALUE.size


func show_dials(board: Board) -> void:
	picture.show_shades(board.dial_shades(node_id), board.neurons_side_by_side(node_id))
