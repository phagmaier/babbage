class_name ListReader
extends VBoxContainer

const COLUMNS := 4
const COLUMNS_WITH_PAIRS := 3
const STRONGEST_SHADE := 0.4

@onready var heading: Label = %ListHeading
@onready var places: SymbolList = %ListPlaces


func _ready() -> void:
	places.set_columns(COLUMNS)


func read(view: BoardView) -> void:
	var outlet := view.list_to_read()
	visible = outlet != BoardView.NO_LIST
	if not visible:
		return
	places.set_columns(COLUMNS)
	show_title("Place by place: %s" % view.title_of_list(outlet))
	places.show_texts(view.board.list_by_symbol(outlet.x, outlet.y))
	shade_list(view, outlet)


func read_against_counts(view: BoardView, level: Level, case_index: int) -> void:
	var outlet := view.list_to_read()
	var pairs := level.learned_and_counted(view.board, case_index)
	if pairs.is_empty() or not view.is_final(outlet):
		read(view)
		return
	show()
	places.set_columns(COLUMNS_WITH_PAIRS)
	show_title("Learned, counted after %s" % level.letter_name_in(case_index))
	places.show_texts(pairs)
	shade_list(view, outlet)


func read_chances(level: Level, case_index: int, report: PickingReport) -> void:
	show()
	var place := level.chances_place(case_index)
	var texts := level.chances_by_symbol(case_index)
	var has_counts := report != null and report.has_tally(case_index)
	if has_counts:
		var tally := report.tally(case_index)
		for letter in texts.size():
			texts[letter] += ", %d×" % tally[letter]
	places.set_columns(COLUMNS_WITH_PAIRS if has_counts else COLUMNS)
	show_title(("Chance and picks %s" if has_counts else "Place by place: chances %s") % place)
	places.show_texts(texts)
	shade_places(level.chance_shares(case_index), Palette.FORWARD)


func show_title(text: String) -> void:
	heading.text = text
	places.accessibility_name = text


func shade_list(view: BoardView, outlet: Vector2i) -> void:
	var color := Palette.signal_color(view.board.carries_blame(outlet.x))
	shade_places(view.board.list_shares(outlet.x, outlet.y), color)


func shade_places(shares: PackedFloat64Array, color: Color) -> void:
	for place in shares.size():
		places.set_item_custom_bg_color(place, Color(color, shares[place] * STRONGEST_SHADE))


func shown_places() -> PackedStringArray:
	return places.shown_texts()
