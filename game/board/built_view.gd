class_name BuiltView
extends PartView

signal opening_requested(part: BuiltView)

const NAMED_WIDTH := 208.0
const DIALS_WIDTH := 252.0
const BUILT_TITLE_LEFT := 14.0
const ROWS_TOP := 36.0
const NAMED_ROW := 34.0
const DIAL_ROW := 44.0
const ROWS_BOTTOM := 6.0
const DIAL_LEFT := 22.0
const DIAL_NAME_LEFT := 144.0
const VALUE_EXTENT := Vector2(100, 28)
const VALUE_RIGHT_GAP := 20.0
const OPEN_EXTENT := Vector2(50, 26)
const OPEN_RIGHT_GAP := 84.0

var open_button := Button.new()


static func create_built(
	id: int,
	part_title: String,
	input_count: int,
	input_names: PackedStringArray,
	dial_count: int,
	dial_names: PackedStringArray
) -> BuiltView:
	var view := BuiltView.new()
	var names_inputs := dial_count == 0 or (input_count > 1 and not input_names.is_empty())
	var slots_height := input_count * NAMED_ROW if names_inputs else dial_count * DIAL_ROW
	var dials_top := ROWS_TOP + slots_height if names_inputs else ROWS_TOP
	var dials_bottom := dials_top + dial_count * DIAL_ROW
	var extent := Vector2(DIALS_WIDTH if dial_count else NAMED_WIDTH, dials_bottom + ROWS_BOTTOM)
	view.prepare_part(id, part_title, extent)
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
	var center := ROWS_TOP + slots_height / 2
	view.place_value(center)
	view.add_output_port(Vector2(extent.x - PORT_OVERHANG, center - PORT_OVERHANG))
	view.add_open_button()
	view.add_remove_button()
	return view


func add_slot(slot: int, middle: float, input_names: PackedStringArray) -> void:
	var slot_name := input_names[slot] if input_names else ORDINALS[slot]
	add_input_port(
		"%s input of %s" % [slot_name, title], Vector2(-PORT_OVERHANG, middle - PORT_OVERHANG)
	)


func add_name(text: String, left: float, middle: float) -> void:
	var label := Label.new()
	label.text = text
	label.theme_type_variation = GameTheme.NODE_TITLE
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.size = Vector2(size.x, NAMED_ROW)
	label.position = Vector2(left, middle - NAMED_ROW / 2)
	add_child(label)


func place_value(middle: float) -> void:
	value_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	value_label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	value_label.size = VALUE_EXTENT
	value_label.position = Vector2(
		size.x - VALUE_RIGHT_GAP - VALUE_EXTENT.x, middle - VALUE_EXTENT.y / 2
	)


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
