class_name LetterGaps
extends VBoxContainer

signal letter_chosen(case_index: int)

const ITEM_WIDTH := 68.0
const NOT_WIRED := "–"
const CLOSE_SHADE := Color(Palette.PASS, 0.25)

var level: Level

@onready var heading: Label = %GapsHeading
@onready var letters: SymbolList = %GapLetters


func _ready() -> void:
	letters.accessibility_name = heading.text
	letters.resized.connect(share_out_columns)
	letters.item_selected.connect(
		func(letter: int) -> void: letter_chosen.emit(level.case_with_letter(letter))
	)


func share_out_columns() -> void:
	var fitting := floori(letters.room_across() / ITEM_WIDTH)
	letters.set_columns(clampi(fitting, 1, level.symbols() if level else 1))


func open(for_level: Level) -> void:
	level = for_level
	share_out_columns()


func show_gaps(board: Board) -> void:
	var likeness := level.likeness(board)
	var texts := PackedStringArray()
	for letter in level.symbols():
		texts.append(
			likeness.text_after(letter) if likeness else "%s %s" % [Level.letter_label(letter), NOT_WIRED]
		)
	letters.show_texts(texts)
	for letter in level.symbols():
		var is_close := likeness != null and likeness.is_close_after(letter)
		letters.set_item_custom_bg_color(letter, CLOSE_SHADE if is_close else Color.TRANSPARENT)


func choose(case_index: int) -> void:
	letters.select(level.letter_in(case_index))
