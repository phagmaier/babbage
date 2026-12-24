class_name TrainingPanel
extends VBoxContainer

signal refused(reason: String)
signal seed_typed(text: String)
signal next_seed_requested
signal advanced
signal save_due
signal paused
signal ended

const SECONDS_BETWEEN_SAVES := 2.0
const NOT_STARTED := "Training hasn’t started yet."
const LOCKED_LOOK := Color(1, 1, 1, 0.5)

var settings: TrainingSettings
var training: Training
var seconds_since_save := 0.0

@onready var settings_rows: VBoxContainer = %Settings
@onready var step_size: NumberField = %StepSize
@onready var rounds: NumberField = %Rounds
@onready var starting_dials: HBoxContainer = %StartingDials
@onready var seed_field: NumberField = %Seed
@onready var next_seed_button: Button = %NextSeed
@onready var plot: TrainingPlot = %TrainingPlot
@onready var progress: Label = %TrainingProgress


func _ready() -> void:
	set_process(false)
	step_size.typed.connect(type_step_size)
	rounds.typed.connect(type_rounds)
	seed_field.takes_repeats = true
	seed_field.typed.connect(seed_typed.emit)
	next_seed_button.pressed.connect(next_seed_requested.emit)
	progress.text = NOT_STARTED


func open(level: Level, target: float) -> void:
	settings = level.training_settings()
	plot.target = target
	if level.is_matched_with_counts():
		plot.zoom_to(TrainingPlot.COUNT_TABLE_LABEL, Level.error_of_equal_chances())
	elif level.holds_out_names():
		plot.zoom_to(TrainingPlot.TARGET_LABEL, Level.error_of_equal_chances())
		plot.hold_out_names(Level.lowest_possible_error_on_few_names())
	elif level.learns_names():
		plot.zoom_to(TrainingPlot.TARGET_LABEL, Level.error_of_equal_chances())
		plot.add_milestone(TrainingPlot.ONE_LETTER_LABEL, Level.best_error_with_one_letter())
	starting_dials.visible = level.has_random_start()
	show_settings()


func show_settings() -> void:
	step_size.show_text(settings.step_size_text())
	rounds.show_text(settings.rounds_text())
	seed_field.show_text(settings.seed_text())
	if plot.errors.is_empty():
		plot.rounds = int(settings.rounds_text())
	plot.queue_redraw()


func type_step_size(text: String) -> void:
	refused.emit(settings.type_step_size(text))
	show_settings()


func type_rounds(text: String) -> void:
	refused.emit(settings.type_rounds(text))
	show_settings()


func is_training() -> bool:
	return training != null


func is_paused() -> bool:
	return is_training() and not is_processing()


func begin(new_training: Training) -> void:
	training = new_training
	seconds_since_save = 0.0
	set_settings_locked(true)
	show_errors(training.rounds())
	set_process(true)


func toggle_pause() -> void:
	set_process(is_paused())
	show_progress(", paused" if is_paused() else "")
	if is_paused():
		paused.emit()


func finish() -> Training:
	var finished := training
	show_errors(training.rounds_done())
	plot.marker = training.kept_point()
	plot.held_out_marker = training.kept_held_out_point()
	training = null
	set_process(false)
	set_settings_locked(false)
	return finished


func set_settings_locked(is_locked: bool) -> void:
	InputLock.set_locked(settings_rows, is_locked)
	settings_rows.modulate = LOCKED_LOOK if is_locked else Color.WHITE


func _process(delta: float) -> void:
	training.advance(delta)
	show_errors(training.rounds())
	advanced.emit()
	seconds_since_save += delta
	if training.is_over():
		ended.emit()
	elif seconds_since_save >= SECONDS_BETWEEN_SAVES:
		seconds_since_save = 0.0
		save_due.emit()


func show_errors(rounds_across: int) -> void:
	plot.errors = training.error_points()
	plot.marker = plot.errors[-1]
	plot.show_held_out_errors(training.held_out_error_points())
	plot.rounds = rounds_across
	plot.queue_redraw()
	show_progress()


func show_progress(note := "") -> void:
	progress.text = "Round %d of %d%s" % [training.rounds_done(), training.rounds(), note]
