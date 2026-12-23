class_name LoopTrack
extends Control

signal changed
signal settled
signal step_removed(step: String, hide_focus: bool)

const FIRST_LEFT := 64.0
const CARD_GAP := 14.0
const CARDS_TOP := 30.0
const BOTTOM_ROOM := 6.0
const RETURN_TOP := 12.0
const RETURN_REACH := 8.0
const LINE_WIDTH := 2.0
const ARROW_REACH := 5.0
const LABEL_PADDING := 8.0
const FONT_SIZE := 14

var cards: Array[StepCard] = []
var rounds := 0
var held: StepCard
var order_when_grabbed := PackedStringArray()


static func left_of(place: int) -> float:
	return FIRST_LEFT + place * (StepCard.EXTENT.x + CARD_GAP)


func _init() -> void:
	custom_minimum_size.y = CARDS_TOP + StepCard.EXTENT.y + BOTTOM_ROOM


func order() -> PackedStringArray:
	var steps := PackedStringArray()
	for card in cards:
		steps.append(card.step)
	return steps


func has_step(step: String) -> bool:
	return order().has(step)


func add_step(step: String) -> StepCard:
	var card := StepCard.create(step)
	card.grabbed.connect(grab)
	card.dragged.connect(drag)
	card.dropped.connect(drop)
	card.shifted.connect(shift)
	card.removal_requested.connect(remove_step)
	cards.append(card)
	add_child(card)
	arrange()
	return card


func remove_step(card: StepCard) -> void:
	var focused := get_viewport().gui_get_focus_owner()
	var hide_focus := focused == null or not focused.has_focus(true)
	if card == held:
		held = null
	cards.erase(card)
	remove_child(card)
	card.queue_free()
	arrange()
	changed.emit()
	settled.emit()
	step_removed.emit(card.step, hide_focus)


func shift(card: StepCard, by: int) -> void:
	if move(card, cards.find(card) + by):
		settled.emit()


func grab(card: StepCard) -> void:
	held = card
	order_when_grabbed = order()
	card.z_index = 1


func drag(card: StepCard, left: float) -> void:
	card.position.x = clampf(left, left_of(0), left_of(cards.size() - 1))
	var place := roundi((card.position.x - left_of(0)) / (left_of(1) - left_of(0)))
	move(card, place)
	queue_redraw()


func drop(card: StepCard) -> void:
	held = null
	card.z_index = 0
	arrange()
	if order() != order_when_grabbed:
		settled.emit()


func move(card: StepCard, place: int) -> bool:
	if place == cards.find(card) or place < 0 or place >= cards.size():
		return false
	cards.erase(card)
	cards.insert(place, card)
	arrange()
	changed.emit()
	return true


func arrange() -> void:
	for place in cards.size():
		var card := cards[place]
		move_child(card, place)
		card.show_place(place, cards.size())
		card.position = Vector2(card.position.x if card == held else left_of(place), CARDS_TOP)
	queue_redraw()


func _draw() -> void:
	if cards.is_empty():
		return
	var middle := CARDS_TOP + StepCard.EXTENT.y / 2
	for place in range(1, cards.size()):
		draw_arrow(PackedVector2Array([
			Vector2(left_of(place) - CARD_GAP, middle), Vector2(left_of(place), middle)
		]))
	var start := left_of(0)
	var end := left_of(cards.size()) - CARD_GAP
	draw_arrow(PackedVector2Array([
		Vector2(end, middle),
		Vector2(end + RETURN_REACH, middle),
		Vector2(end + RETURN_REACH, RETURN_TOP),
		Vector2(start - RETURN_REACH * 2, RETURN_TOP),
		Vector2(start - RETURN_REACH * 2, middle),
		Vector2(start, middle),
	]))
	draw_rounds((start + end) / 2)


func draw_arrow(path: PackedVector2Array) -> void:
	draw_polyline(path, Palette.MUTED, LINE_WIDTH, true)
	var tip := path[-1]
	draw_colored_polygon(PackedVector2Array([
		tip, tip + Vector2(-ARROW_REACH * 1.6, -ARROW_REACH), tip + Vector2(-ARROW_REACH * 1.6, ARROW_REACH)
	]), Palette.MUTED)


func draw_rounds(middle: float) -> void:
	var font := get_theme_default_font()
	var text := "%d rounds" % rounds
	var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
	var left := middle - width / 2
	draw_rect(
		Rect2(left - LABEL_PADDING, 0, width + LABEL_PADDING * 2, RETURN_TOP * 2), Palette.INK
	)
	var rise := (font.get_ascent(FONT_SIZE) - font.get_descent(FONT_SIZE)) / 2
	draw_string(
		font,
		Vector2(left, RETURN_TOP + rise),
		text,
		HORIZONTAL_ALIGNMENT_LEFT,
		-1,
		FONT_SIZE,
		Palette.MUTED
	)
