class_name CurvePanel
extends VBoxContainer

signal held
signal turned(setting: float)
signal refused(reason: String)

var machine := Board.with_one_dial()
var dial := DialControl.new()

@onready var dial_id := machine.part_nodes()[0]
@onready var dial_place: Control = %DialPlace
@onready var error: Label = %CurveError
@onready var plot: CurvePlot = %Plot


func _ready() -> void:
	dial.held.connect(held.emit)
	dial.turned.connect(turn)
	dial.typed.connect(type)
	dial_place.add_child(dial)


func setting() -> float:
	return machine.setting_of(dial_id, 0)


func set_dial(new_setting: float) -> void:
	machine.turn_dial(dial_id, 0, new_setting)
	dial.show_setting(setting(), machine.setting_text(dial_id, 0))


func turn(towards: float) -> void:
	set_dial(towards)
	turned.emit(setting())


func type(text: String) -> void:
	var refusal := machine.type_dial(dial_id, 0, text)
	refused.emit(refusal)
	if not refusal:
		turn(setting())


func show_curve(level: Level, board: Board, case_index: int) -> void:
	var error_text := level.error_text_at(case_index, setting())
	error.text = "Error %s" % error_text
	plot.curve = level.curve_points(case_index)
	plot.marker = Vector2(setting(), level.error_at(case_index, setting()))
	plot.slope_line = level.slope_line(board, case_index, setting())
	plot.steps = level.steps_from(board, case_index, setting())
	plot.accessibility_name = "Error curve. At setting %s the error is %s." % [
		machine.setting_text(dial_id, 0), error_text
	]
	plot.queue_redraw()
