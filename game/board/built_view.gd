class_name BuiltView
extends PartView

signal opening_requested(part: BuiltView)

const ONE_DIAL_WIDTH := 184.0
const NAMED_WIDTH := 208.0
const WIDE_WIDTH := 252.0
const BUILT_TITLE_LEFT := 14.0
const ROWS_TOP := 36.0
const NAMED_ROW := 34.0
const OUTPUT_ROW := 50.0
const OUTPUT_NAME_RISE := 12.0
const OUTPUT_VALUE_DROP := 10.0
const DIAL_ROW := 44.0
const ROWS_BOTTOM := 6.0
const DIAL_LEFT := 22.0
const DIAL_NAME_LEFT := 144.0
const VALUE_EXTENT := Vector2(100, 28)
const VALUE_RIGHT_GAP := 20.0
const OPEN_EXTENT := Vector2(50, 26)
const OPEN_RIGHT_GAP := 84.0
const TITLE_RIGHT_GAP := 10.0

var open_button := Button.new()


static func create_built(board: Board, id: int) -> BuiltView:
	var view := BuiltView.new()
	var input_count := board.input_count(id)
	var input_names := board.input_names(id)
	var dial_count := board.dial_count(id)
	var dial_names := board.dial_names(id)
	view.output_names = board.output_names(id)
	var names_inputs := dial_count == 0 or (input_count > 1 and not input_names.is_empty())
	var slots_height := maxf(
		input_count * NAMED_ROW if names_inputs else dial_count * DIAL_ROW,
		view.output_names.size() * OUTPUT_ROW
	)
	var dials_top := ROWS_TOP + slots_height if names_inputs else ROWS_TOP
	var dials_bottom := dials_top + dial_count * DIAL_ROW
	var width := WIDE_WIDTH if dial_count or view.output_names else NAMED_WIDTH
	if dial_count == 1 and not dial_names:
		width = ONE_DIAL_WIDTH
	width = maxf(width, width_for_title(board.title_of(id)))
	view.prepare_part(id, board.title_of(id), Vector2(width, dials_bottom + ROWS_BOTTOM))
	view.title_label.position = Vector2(BUILT_TITLE_LEFT, 8)
	for dial in dial_count:
		var middle := dials_top + (dial + 0.5) * DIAL_ROW
		view.add_dial(Vector2(DIAL_LEFT, middle - DialKnob.EXTENT / 2))
		if dial_names:
			view.dials[dial].field.accessibility_name = "Type a number for %s" % dial_names[dial]
			view.add_name(dial_names[dial], DIAL_NAME_LEFT, middle)
	for slot in input_count:
		var middle := ROWS_TOP + (slot + 0.5) * slots_height / input_count
		if names_inputs:
			view.add_name(input_names[slot], TITLE_LEFT, middle)
		view.add_slot(slot, middle, input_names)
	if view.output_names:
		for slot in view.output_names.size():
			view.add_named_output(
				slot, ROWS_TOP + (slot + 0.5) * slots_height / view.output_names.size()
			)
	else:
		view.add_only_output(ROWS_TOP + slots_height / 2)
	view.add_open_button()
	view.open_button.visible = board.is_built_by_player(id)
	view.add_remove_button()
	return view


static func width_for_title(part_title: String) -> float:
	var title_width := ThemeDB.fallback_font.get_string_size(
		part_title, HORIZONTAL_ALIGNMENT_LEFT, -1, GameTheme.NODE_TITLE_SIZE
	).x
	return BUILT_TITLE_LEFT + ceilf(title_width) + TITLE_RIGHT_GAP + OPEN_RIGHT_GAP


func add_only_output(middle: float) -> void:
	place_value(value_labels[0], middle)
	add_output_port(title, Vector2(size.x - PORT_OVERHANG, middle - PORT_OVERHANG))


func add_named_output(slot: int, middle: float) -> void:
	if slot == value_labels.size():
		add_value_label()
	var label := add_name(output_names[slot], 0, middle - OUTPUT_NAME_RISE)
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	label.size.x = size.x - VALUE_RIGHT_GAP
	place_value(value_labels[slot], middle + OUTPUT_VALUE_DROP)
	add_output_port(
		"%s of %s" % [output_names[slot], title],
		Vector2(size.x - PORT_OVERHANG, middle - PORT_OVERHANG)
	)


func add_slot(slot: int, middle: float, input_names: PackedStringArray) -> void:
	var slot_name := input_names[slot] if input_names else ORDINALS[slot]
	add_input_port(
		"%s input of %s" % [slot_name, title], Vector2(-PORT_OVERHANG, middle - PORT_OVERHANG)
	)


func add_name(text: String, left: float, middle: float) -> Label:
	var label := Label.new()
	label.text = text
	label.theme_type_variation = GameTheme.NODE_TITLE
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.size = Vector2(size.x, NAMED_ROW)
	label.position = Vector2(left, middle - NAMED_ROW / 2)
	add_child(label)
	return label


func place_value(label: Label, middle: float) -> void:
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.size = VALUE_EXTENT
	label.position = Vector2(
		size.x - VALUE_RIGHT_GAP - VALUE_EXTENT.x, middle - VALUE_EXTENT.y / 2
	)


func make_room_for_list(label: Label, is_list: bool) -> void:
	super(label, is_list)
	label.size = VALUE_EXTENT


func add_open_button() -> void:
	open_button.text = "Open"
	open_button.theme_type_variation = GameTheme.SMALL_BUTTON
	open_button.accessibility_name = "Open %s to see your wiring inside" % title
	open_button.tooltip_text = "See your wiring inside"
	open_button.size = OPEN_EXTENT
	open_button.position = Vector2(size.x - OPEN_RIGHT_GAP, 4)
	open_button.pressed.connect(func() -> void: opening_requested.emit(self))
	add_child(open_button)


func hide_buttons() -> void:
	super()
	open_button.hide()
