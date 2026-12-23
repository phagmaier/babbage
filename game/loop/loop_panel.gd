class_name LoopPanel
extends VBoxContainer

signal changed
signal settled

const HELP_START := "Tab reaches every step."
const HELP_CARD := "Left and Right move this step. Delete takes it out."
const HELP_ADD := "Press Enter to put this step at the end of the loop."

var step_buttons: Dictionary[String, Button] = {}

@onready var setup: Label = %LoopSetup
@onready var buttons: HBoxContainer = %StepButtons
@onready var track: LoopTrack = %LoopTrack
@onready var empty_hint: Label = %LoopEmptyHint
@onready var error_heading: Label = %ErrorHeading
@onready var rows: VBoxContainer = %RoundRows
@onready var status: Label = %LoopStatus
@onready var help: Label = %LoopHelp


func _ready() -> void:
	track.changed.connect(show_change)
	track.settled.connect(settled.emit)
	track.step_removed.connect(return_step)
	get_viewport().gui_focus_changed.connect(show_help_for)
	help.text = HELP_START


func open(level: Level, steps: PackedStringArray) -> void:
	setup.text = level.loop_setup()
	track.rounds = level.loop_rounds()
	for step in LoopRun.step_names():
		offer_step(step)
	for step in steps:
		track.add_step(step)
	clear_run()


func offer_step(step: String) -> void:
	var button := Button.new()
	button.text = LoopRun.step_title(step)
	button.accessibility_name = "Add a step: %s" % button.text
	button.pressed.connect(func() -> void: add_step(step, not button.has_focus(true)))
	step_buttons[step] = button
	buttons.add_child(button)


func add_step(step: String, hide_focus: bool) -> void:
	var card := track.add_step(step)
	card.grab_focus(hide_focus)
	show_change()
	settled.emit()


func return_step(step: String, hide_focus: bool) -> void:
	step_buttons[step].grab_focus(hide_focus)


func order() -> PackedStringArray:
	return track.order()


func show_change() -> void:
	clear_run()
	changed.emit()


func clear_run() -> void:
	for row in rows.get_children():
		rows.remove_child(row)
		row.queue_free()
	error_heading.hide()
	for step in step_buttons:
		var is_used := track.has_step(step)
		step_buttons[step].disabled = is_used
		step_buttons[step].focus_mode = Control.FOCUS_NONE if is_used else Control.FOCUS_ALL
	empty_hint.show()
	empty_hint.text = (
		"Run the loop to see what every step does in each round."
		if track.cards
		else "Click a step to put it in the loop."
	)


func show_run(run: LoopRun) -> void:
	clear_run()
	if track.cards.is_empty():
		return
	empty_hint.hide()
	var step_count := track.cards.size()
	error_heading.position.x = LoopTrack.left_of(step_count)
	error_heading.show()
	rows.add_child(RoundRow.create_start(run, step_count))
	for round_index in run.round_count():
		rows.add_child(RoundRow.create_round(run, round_index, step_count))


func say(message: String) -> void:
	status.text = message


func show_help_for(control: Control) -> void:
	if control is StepCard and control.has_focus(true):
		help.text = HELP_CARD
	elif control is Button and control in step_buttons.values() and control.has_focus(true):
		help.text = HELP_ADD
	else:
		help.text = HELP_START
