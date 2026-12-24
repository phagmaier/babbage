class_name RoundRow
extends Control

const ROW_HEIGHT := 26.0
const ROW_HEIGHT_WITH_NOTE := 40.0
const TEXT_HEIGHT := 22.0
const NOTE_TOP := 19.0
const BAR_HEIGHT := 20.0
const BAR_RIGHT_GAP := 8.0
const BAR_PADDING := 6.0
const SMALLEST_BAR := 2.0
const BAR_COLOR := Color(Palette.FORWARD, 0.3)

var heading: Label
var results: Array[Label] = []
var notes: Array[Label] = []
var error: Label
var error_left := 0.0
var error_share := 0.0


static func create(title: String, step_count: int) -> RoundRow:
	var row := RoundRow.new()
	row.custom_minimum_size.y = ROW_HEIGHT
	row.heading = row.add_text(title, 0, 0, Palette.MUTED)
	row.error_left = LoopTrack.left_of(step_count)
	return row


static func create_start(run: LoopRun, step_count: int) -> RoundRow:
	var row := create("Start", step_count)
	row.show_error(run.first_error_text(), run.first_error_share())
	return row


static func create_round(run: LoopRun, round_index: int, step_count: int) -> RoundRow:
	var row := create("Round %d" % (round_index + 1), step_count)
	for step in run.result_count(round_index):
		var color := Palette.signal_color(run.is_blame(round_index, step))
		if run.is_stuck(round_index, step):
			color = Palette.FAIL
		var left := LoopTrack.left_of(step) + StepCard.PADDING
		row.results.append(row.add_text(run.result_text(round_index, step), left, 0, color))
		var note := run.result_note(round_index, step)
		row.notes.append(row.add_text(note, left, NOTE_TOP, Palette.MUTED))
		if note:
			row.custom_minimum_size.y = ROW_HEIGHT_WITH_NOTE
	if run.has_error(round_index):
		row.show_error(run.round_error_text(round_index), run.round_error_share(round_index))
	return row


func show_error(text: String, share: float) -> void:
	error = add_text(text, error_left + BAR_PADDING, 0, Palette.TEXT)
	error.accessibility_name = "Error %s" % text
	error_share = share
	queue_redraw()


func add_text(text: String, left: float, top: float, color: Color) -> Label:
	var label := SpokenLabel.new()
	label.text = text
	label.theme_type_variation = GameTheme.NODE_TITLE
	label.add_theme_color_override(&"font_color", color)
	label.position = Vector2(left, top)
	label.size.y = TEXT_HEIGHT
	add_child(label)
	return label


func bar() -> Rect2:
	var room := size.x - error_left - BAR_RIGHT_GAP
	var top := (TEXT_HEIGHT - BAR_HEIGHT) / 2
	return Rect2(error_left, top, maxf(room * error_share, SMALLEST_BAR), BAR_HEIGHT)


func _draw() -> void:
	if error:
		draw_rect(bar(), BAR_COLOR)
