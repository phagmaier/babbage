class_name ListReader
extends VBoxContainer

const COLUMNS := 4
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
	var gaps := places.get_theme_constant(&"h_separation") * COLUMNS
	places.fixed_column_width = floori((places.size.x - edges - gaps) / COLUMNS)


func read(view: BoardView) -> void:
	var outlet := view.list_to_read()
	visible = outlet != BoardView.NO_LIST
	if not visible:
		return
	heading.text = "Place by place: %s" % view.title_of_list(outlet)
	places.accessibility_name = heading.text
	show_places(view.board.list_by_symbol(outlet.x, outlet.y))
	var color := Palette.signal_color(view.board.carries_blame(outlet.x))
	var shares := view.board.list_shares(outlet.x, outlet.y)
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
