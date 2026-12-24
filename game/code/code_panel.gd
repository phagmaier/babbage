class_name CodePanel
extends VBoxContainer

signal changed
signal settled
signal run_requested
signal left
signal delayed
signal ended

const SECONDS_BEFORE_SAVING := 1.0
const SECONDS_BEFORE_DELAYED := 0.3
const NO_LINE := -1
const HELP_PASSING := "Tab moves on until you start typing. Ctrl+Enter runs the code."
const HELP_TYPING := "Tab indents. Escape leaves the code. Ctrl+Enter runs it."

var trial: PickingTrial
var seconds_running := 0.0
var seen_text := ""
var saved_text := ""
var save_timer := Timer.new()

@onready var editor: CodeEditor = %CodeEditor
@onready var status: Label = %CodeStatus
@onready var help: Label = %CodeHelp


func _ready() -> void:
	set_process(false)
	save_timer.one_shot = true
	save_timer.wait_time = SECONDS_BEFORE_SAVING
	save_timer.timeout.connect(settle)
	add_child(save_timer)
	editor.text_changed.connect(note_change)
	editor.focus_exited.connect(settle)
	editor.run_requested.connect(run_requested.emit)
	editor.left.connect(left.emit)
	editor.typing_changed.connect(show_help)
	show_help()


func open(text: String) -> void:
	editor.text = text
	editor.clear_undo_history()
	seen_text = editor.text
	forget_changes()


func note_change() -> void:
	if editor.text == seen_text:
		return
	seen_text = editor.text
	save_timer.start()
	editor.mark_line(NO_LINE)
	changed.emit()


func settle() -> void:
	if editor.text != saved_text:
		saved_text = editor.text
		settled.emit()


func forget_changes() -> void:
	saved_text = editor.text


func is_running() -> bool:
	return trial != null


func run(new_trial: PickingTrial) -> void:
	trial = new_trial
	seconds_running = 0.0
	editor.editable = false
	set_process(true)
	advance()


func finish() -> PickingTrial:
	var finished := trial
	trial = null
	editor.editable = true
	set_process(false)
	return finished


func _process(delta: float) -> void:
	var is_newly_delayed := seconds_running < SECONDS_BEFORE_DELAYED
	seconds_running += delta
	if is_newly_delayed and seconds_running >= SECONDS_BEFORE_DELAYED:
		delayed.emit()
	advance()


func advance() -> void:
	trial.advance()
	if trial.is_over():
		ended.emit()


func say(text: String) -> void:
	status.text = text


func show_help() -> void:
	help.text = HELP_TYPING if editor.is_typing else HELP_PASSING
