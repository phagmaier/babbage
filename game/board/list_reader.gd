class_name ListReader
extends VBoxContainer

const COLUMNS := 4
const COLUMNS_WITH_COUNTS := 3
const STRONGEST_SHADE := 0.4

@onready var heading: Label = %ListHeading
@onready var places: ItemList = %ListPlaces


func _ready() -> void:
	places.max_columns = COLUMNS
	places.resized.connect(fit_columns)
	places.gui_input.connect(step_across_rows)


func step_across_rows(event: InputEvent) -> void:
	var step := 0
	if event.is_action_pressed(&"ui_right", true):
		step = 1
	elif event.is_action_pressed(&"ui_left", true):
		step = -1
	if step == 0:
		return
	places.accept_event()
	var selected := places.get_selected_items()
	var from := selected[0] if selected else -1
	places.select(clampi(from + step, 0, places.item_count - 1))


func fit_columns() -> void:
	var edges := places.get_theme_stylebox(&"panel").get_minimum_size().x
	var columns := places.max_columns
	var gaps := places.get_theme_constant(&"h_separation") * columns
	places.fixed_column_width = maxi(floori((places.size.x - edges - gaps) / columns), 0)


func read(view: BoardView) -> void:
	var outlet := view.list_to_read()
	visible = outlet != BoardView.NO_LIST
	if not visible:
		return
	show_title("Place by place: %s" % view.title_of_list(outlet))
	show_places(view.board.list_by_symbol(outlet.x, outlet.y))
	var color := Palette.signal_color(view.board.carries_blame(outlet.x))
	shade_places(view.board.list_shares(outlet.x, outlet.y), color)


func read_chances(level: Level, case_index: int, report: PickingReport) -> void:
	show()
	var place := level.chances_place(case_index)
	var texts := level.chances_by_symbol(case_index)
	var has_counts := report != null and report.has_tally(case_index)
	if has_counts:
		var tally := report.tally(case_index)
		for letter in texts.size():
			texts[letter] += ", %d×" % tally[letter]
	places.max_columns = COLUMNS_WITH_COUNTS if has_counts else COLUMNS
	fit_columns()
	show_title(("Chance and picks %s" if has_counts else "Place by place: chances %s") % place)
	show_places(texts)
	shade_places(level.chance_shares(case_index), Palette.FORWARD)


func show_title(text: String) -> void:
	heading.text = text
	places.accessibility_name = text


func shade_places(shares: PackedFloat64Array, color: Color) -> void:
	for place in shares.size():
		places.set_item_custom_bg_color(place, Color(color, shares[place] * STRONGEST_SHADE))


func show_places(texts: PackedStringArray) -> void:
	if texts == shown_places():
		return
	var selected := places.get_selected_items()
	places.clear()
	for text in texts:
		places.set_item_tooltip_enabled(places.add_item(text), false)
	if selected and selected[0] < texts.size():
		places.select(selected[0])


func shown_places() -> PackedStringArray:
	var texts := PackedStringArray()
	for place in places.item_count:
		texts.append(places.get_item_text(place))
	return texts
