class_name LevelView
extends HBoxContainer

signal left
signal level_requested(index: int)
signal ending_requested(index: int)
signal sounded(effect: Sounds.Effect)

const BOARD_SCENE := preload("res://board/board.tscn")
const FIRST_HINT := "Show a hint"
const NEXT_HINT := "Show the next hint"
const NO_MORE_HINTS := "No more hints"
const NEXT_LEVEL := "Next level"
const END_OF_CHAPTER := "End of chapter"
const RUN_LOOP := "Run the loop"
const RUN_CODE := "Run the code"
const RUNNING_CODE := "Your code is still picking letters…"
const TRAIN := "Train"
const PAUSE := "Pause"
const RESUME := "Resume"
const LOOP_RESET_WARNING := (
	"This empties the loop and marks the level unsolved. The Trainer leaves your toolbox until you"
	+ " solve it again. Other levels keep their boards."
)
const CODE_RESET_WARNING := (
	"This brings back the code the level started with and marks the level unsolved. The Picker"
	+ " leaves your toolbox until you solve it again. Other levels keep their work."
)
const VOICE_RESET_WARNING := (
	"This brings back the code the level started with and marks the level unsolved. Babbage’s voice"
	+ " leaves your toolbox until you solve it again. Other levels keep their work."
)
const HELD_OUT_RESET_WARNING := (
	"This starts the level over with untrained dials and marks it unsolved. The Test split leaves"
	+ " your toolbox until you solve it again. Other levels keep their boards."
)
const SKIPPED_RESET_WARNING := (
	"This clears the board and marks the level unsolved. Its parts stay in your toolbox,"
	+ " because you passed its skip challenge. Other levels keep their boards."
)
const SKIPPED_CODE_RESET_WARNING := (
	"This brings back the code the level started with and marks the level unsolved. The game’s own"
	+ " Picker takes the place of yours, because you passed its skip challenge. Other levels keep"
	+ " their work."
)
const CODE_CHALLENGE_RESET_WARNING := (
	"This brings back the code the challenge started with and marks it unsolved. What it unlocked"
	+ " leaves your toolbox until you pass it again, unless you solved the level that teaches it."
	+ " Other levels keep their work."
)

var campaign: Campaign
var index: int
var level: Level
var extra_card: CaseCard
var case_group := ButtonGroup.new()
var opened_part: BuiltView
var opened_board: BoardView
var shown_case := 0
var code_report: CodeReport

@onready var brief: ScrollView = %Brief
@onready var map_button: Button = %MapButton
@onready var title: Label = %Title
@onready var story: VBoxContainer = %Story
@onready var goal: Label = %Goal
@onready var hints: VBoxContainer = %Hints
@onready var hint_button: Button = %HintButton
@onready var reset: ConfirmButton = %ResetLevel
@onready var work: ScrollView = %Work
@onready var board_view: BoardView = %Board
@onready var loop: LoopPanel = %Loop
@onready var code: CodePanel = %Code
@onready var list_reader: ListReader = %ListReader
@onready var voice_panel: VoicePanel = %Voice
@onready var curve: CurvePanel = %Curve
@onready var training_panel: TrainingPanel = %Training
@onready var map: MixMapView = %MixMap
@onready var gaps: LetterGaps = %Gaps
@onready var plot_place: VBoxContainer = %PlotPlace
@onready var score: HBoxContainer = %Score
@onready var average_error: Label = %AverageError
@onready var error_goal: Label = %ErrorGoal
@onready var cases: HBoxContainer = %Cases
@onready var message: Label = %Message
@onready var run_button: Button = %RunButton
@onready var stop_button: Button = %StopButton
@onready var next_button: Button = %NextButton
@onready var inside: VBoxContainer = %Inside
@onready var inside_caption: Label = %InsideCaption
@onready var inside_room: ScrollView = %InsideRoom
@onready var close_button: Button = %CloseInside
@onready var problem: Label = %Problem


func _ready() -> void:
	hint_button.text = FIRST_HINT
	hint_button.pressed.connect(show_next_hint)
	run_button.pressed.connect(run)
	stop_button.pressed.connect(stop_training)
	map_button.pressed.connect(leave)
	next_button.pressed.connect(move_on)
	reset.confirmed.connect(start_over)
	reset.question_shown.connect(brief.ensure_control_visible)
	board_view.changed.connect(forget_results)
	board_view.changed.connect(compare_guesses)
	board_view.changed.connect(show_score)
	board_view.changed.connect(show_curve)
	board_view.changed.connect(show_map)
	board_view.changed.connect(show_gaps)
	board_view.settled.connect(keep_board)
	board_view.refreshed.connect(read_list)
	board_view.sounded.connect(sounded.emit)
	loop.changed.connect(forget_results)
	loop.settled.connect(keep_loop)
	code.changed.connect(forget_code_report)
	code.settled.connect(keep_code)
	code.run_requested.connect(run)
	code.left.connect(func() -> void: run_button.grab_focus())
	code.delayed.connect(show_delay)
	code.ended.connect(show_code_report)
	voice_panel.temperature_settled.connect(keep_temperature)
	curve.turned.connect(explore)
	curve.held.connect(board_view.drop_wire)
	curve.refused.connect(board_view.say)
	training_panel.refused.connect(board_view.say)
	training_panel.seed_typed.connect(start_from_typed_seed)
	training_panel.next_seed_requested.connect(start_from_next_seed)
	training_panel.advanced.connect(show_training)
	training_panel.save_due.connect(keep_training_soon)
	training_panel.paused.connect(keep_training)
	training_panel.ended.connect(stop_training)
	gaps.letter_chosen.connect(compare_letter)
	board_view.opening_requested.connect(look_inside)
	close_button.pressed.connect(close_inside)


func open(for_campaign: Campaign, at_index: int) -> void:
	campaign = for_campaign
	index = at_index
	title.text = campaign.heading(index)
	var mistake := campaign.problem(index)
	if mistake:
		show_problem(mistake)
	else:
		start()


func show_problem(text: String) -> void:
	goal.hide()
	hint_button.hide()
	reset.hide()
	work.hide()
	problem.text = text
	problem.show()


func start() -> void:
	level = campaign.level(index)
	goal.text = level.goal()
	for paragraph in level.story():
		story.add_child(paragraph_label(paragraph))
	if level.has_loop():
		start_loop()
	elif level.has_code():
		start_code()
	else:
		start_board()
	if campaign.is_skipped(index):
		reset.warning_label.text = SKIPPED_CODE_RESET_WARNING if level.has_code() else SKIPPED_RESET_WARNING
	offer_next_level()


func start_loop() -> void:
	board_view.hide()
	cases.hide()
	loop.open(level, campaign.loop_steps(index))
	loop.show()
	run_button.text = RUN_LOOP
	reset.warning_label.text = LOOP_RESET_WARNING


func start_code() -> void:
	board_view.hide()
	code.open(campaign.code(index))
	code.show()
	run_button.text = RUN_CODE
	if level.speaks():
		reset.warning_label.text = VOICE_RESET_WARNING
	elif campaign.skipped_labels(index):
		reset.warning_label.text = CODE_CHALLENGE_RESET_WARNING
	else:
		reset.warning_label.text = CODE_RESET_WARNING
	for case_index in level.visible_cases():
		add_code_card(case_index)
	show_code_case(0)
	show_voice()


func show_voice() -> void:
	voice_panel.visible = level.speaks() and campaign.is_solved(index)
	if voice_panel.visible:
		voice_panel.open(campaign.voice(), campaign.temperature(index))


func keep_temperature(temperature: float) -> void:
	campaign.keep_temperature(index, temperature)
	code.say(campaign.save_problem())


func start_board() -> void:
	curve.visible = level.has_curve()
	map.visible = level.has_map()
	map.open(level)
	board_view.open(level, campaign.parts_for(index), campaign.board(index), campaign.places(index))
	if level.is_matched_with_counts():
		start_gaps()
	else:
		for case_index in level.visible_cases():
			add_card(case_index)
	show_case(0)
	score.visible = level.is_tuned() or level.is_matched_with_counts()
	training_panel.visible = level.has_training()
	if level.has_training():
		training_panel.open(level, campaign.target_error(index))
		run_button.text = TRAIN
	if level.is_matched_with_counts() or level.learns_names():
		show_plot_beside_results()
	if level.holds_out_names():
		reset.warning_label.text = HELD_OUT_RESET_WARNING
	show_score()


func start_gaps() -> void:
	cases.hide()
	gaps.open(level)
	gaps.show()
	gaps.show_gaps(board_view.board)


func show_plot_beside_results() -> void:
	training_panel.plot.reparent(plot_place, false)
	plot_place.show()


func start_over() -> void:
	campaign.reset_level(index)
	if campaign.save_problem():
		if opened_board:
			close_inside()
		say(campaign.save_problem())
	else:
		code.forget_changes()
		level_requested.emit(index)


func keep_board() -> void:
	campaign.keep_board(index, board_view.board, board_view.places())
	board_view.say(campaign.save_problem())
	show_score()


func keep_loop() -> void:
	campaign.keep_loop(index, loop.order())
	loop.say(campaign.save_problem())


func keep_code() -> void:
	var refusal := campaign.keep_code(index, code.editor.text)
	code.say(refusal if refusal else campaign.save_problem())


func say(text: String) -> void:
	if level.has_loop():
		loop.say(text)
	elif level.has_code():
		code.say(text)
	else:
		board_view.say(text)


func show_score() -> void:
	if level.has_training():
		var texts := (
			campaign.score_in_training(index, training_panel.training)
			if training_panel.is_training()
			else campaign.score_against_target(index, board_view.board)
		)
		average_error.text = texts[0]
		error_goal.text = texts[1]
		return
	average_error.text = "Average error %s" % level.average_error_text(board_view.board)
	error_goal.text = "Get it below %s. Your best so far: %s" % [
		level.error_limit_text(), campaign.best_error_text(index)
	]


func look_inside(part: BuiltView) -> void:
	board_view.drop_wire()
	var contents := campaign.look_inside(board_view.board, part.node_id)
	if contents.refusal:
		board_view.say(contents.refusal)
		return
	var hide_focus := not part.open_button.has_focus(true)
	opened_part = part
	opened_board = BOARD_SCENE.instantiate()
	opened_board.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	opened_board.size_flags_vertical = Control.SIZE_EXPAND_FILL
	inside_room.add_child(opened_board)
	opened_board.refreshed.connect(read_list)
	opened_board.open_for_looking(contents.level, contents.board, contents.places)
	inside_caption.text = contents.caption
	work.hide()
	curve.hide()
	training_panel.hide()
	inside.show()
	close_button.grab_focus(hide_focus)


func close_inside() -> void:
	var hide_focus := not close_button.has_focus(true)
	inside.hide()
	opened_board.queue_free()
	opened_board = null
	work.show()
	read_list()
	curve.visible = level.has_curve()
	training_panel.visible = level.has_training()
	opened_part.open_button.grab_focus(hide_focus)


func _unhandled_key_input(event: InputEvent) -> void:
	if opened_board and event.is_action_pressed(&"ui_cancel"):
		get_viewport().set_input_as_handled()
		close_inside()


func read_list() -> void:
	if opened_board:
		list_reader.read(opened_board)
	elif level.is_matched_with_counts():
		list_reader.read_against_counts(board_view, level, shown_case)
	else:
		list_reader.read(board_view)


func offer_next_level() -> void:
	var has_ending := not level.ending().is_empty()
	next_button.text = END_OF_CHAPTER if has_ending else NEXT_LEVEL
	var has_next := campaign.next_open_level(index) != Campaign.NO_LEVEL
	next_button.visible = campaign.is_solved(index) if has_ending else has_next
	run_button.theme_type_variation = &"" if next_button.visible else GameTheme.PRIMARY_BUTTON


func leave() -> void:
	end_training()
	left.emit()


func _exit_tree() -> void:
	code.settle()
	end_training()


func end_training() -> void:
	if training_panel.is_training():
		campaign.end_training(index, training_panel.finish(), board_view.places())


func move_on() -> void:
	if level.ending().is_empty():
		level_requested.emit(campaign.next_open_level(index))
	else:
		ending_requested.emit(index)


func add_card(case_index: int) -> CaseCard:
	var card := CaseCard.create(case_index, level.case_text(case_index), case_group)
	card.pressed.connect(func() -> void: show_case(case_index))
	card.show_comparison(level.comparison_text(board_view.board, case_index))
	cases.add_child(card)
	return card


func show_case(case_index: int) -> void:
	for card: CaseCard in cases.get_children():
		card.set_pressed_no_signal(card.case_index == case_index)
	shown_case = case_index
	level.show_case(board_view.board, case_index)
	board_view.refresh()
	if level.has_curve():
		curve.set_dial(level.setting_in(case_index))
		show_curve()
	show_map()
	if level.is_matched_with_counts():
		gaps.choose(case_index)


func compare_letter(case_index: int) -> void:
	board_view.chosen_list = BoardView.NO_LIST
	show_case(case_index)


func show_gaps() -> void:
	if level.is_matched_with_counts():
		gaps.show_gaps(board_view.board)


func explore(setting: float) -> void:
	for card: CaseCard in cases.get_children():
		card.set_pressed_no_signal(false)
	level.show_setting(board_view.board, shown_case, setting)
	board_view.refresh()
	show_curve()


func show_curve() -> void:
	if level.has_curve():
		curve.show_curve(level, board_view.board, shown_case)


func show_map() -> void:
	if level.has_map():
		map.show_machine(board_view.board, shown_case)


func start_from_typed_seed(text: String) -> void:
	show_starting_dials(training_panel.settings.start_from_typed_seed(text, board_view.board))


func start_from_next_seed() -> void:
	show_starting_dials(training_panel.settings.start_from_next_seed(board_view.board))


func show_starting_dials(refusal: String) -> void:
	training_panel.show_settings()
	if refusal:
		board_view.say(refusal)
	else:
		board_view.accept_change()


func run() -> void:
	if level.has_loop():
		run_loop()
	elif level.has_code():
		run_code()
	elif level.has_training():
		train_or_pause()
	else:
		run_tests()


func train_or_pause() -> void:
	if training_panel.is_training():
		training_panel.toggle_pause()
	else:
		train()
	show_training_buttons()


func train() -> void:
	forget_results()
	set_board_locked(true)
	var start := campaign.begin_training(index, board_view.board, training_panel.settings)
	if start.refusal:
		set_board_locked(false)
		show_message(start.refusal, false)
	else:
		training_panel.begin(start.training)


func show_training() -> void:
	training_panel.training.show_dials(board_view.board)
	show_trained_board()


func show_trained_board() -> void:
	board_view.refresh()
	compare_guesses()
	show_score()
	show_map()
	show_gaps()


func keep_training() -> void:
	campaign.keep_training(index, training_panel.training, board_view.places())
	board_view.say(campaign.save_problem())


func keep_training_soon() -> void:
	campaign.keep_training_soon(index, training_panel.training, board_view.places())
	board_view.say(campaign.save_problem())


func stop_training() -> void:
	if not training_panel.is_training():
		return
	var finished := training_panel.finish()
	var result := campaign.end_training(index, finished, board_view.places())
	finished.keep_dials(board_view.board)
	show_trained_board()
	set_board_locked(false)
	board_view.say(campaign.save_problem())
	show_message(result.message, result.is_solved)
	offer_next_level()
	show_training_buttons()
	get_tree().process_frame.connect(work.ensure_control_visible.bind(message), CONNECT_ONE_SHOT)


func set_board_locked(is_locked: bool) -> void:
	board_view.set_locked(is_locked)
	reset.set_locked(is_locked)


func show_training_buttons() -> void:
	var hide_focus := not stop_button.has_focus(true)
	if stop_button.has_focus() and not training_panel.is_training():
		run_button.grab_focus(hide_focus)
	stop_button.visible = training_panel.is_training()
	if training_panel.is_paused():
		run_button.text = RESUME
	else:
		run_button.text = PAUSE if training_panel.is_training() else TRAIN
	if training_panel.is_training():
		next_button.hide()
		run_button.theme_type_variation = GameTheme.PRIMARY_BUTTON


func run_loop() -> void:
	var result := campaign.run_loop(index, loop.order())
	loop.say(campaign.save_problem())
	loop.show_run(result)
	show_message(result.message(), result.is_solved())
	offer_next_level()
	await get_tree().process_frame
	work.ensure_control_visible(message)


func run_code() -> void:
	if code.is_running():
		return
	code.note_change()
	code.settle()
	forget_code_report()
	var start := campaign.begin_code_trial(index, code.editor.text)
	if start.refusal:
		show_message(start.refusal, false)
		return
	reset.set_locked(true)
	code.run(start.trial)


func show_delay() -> void:
	message.text = RUNNING_CODE
	message.add_theme_color_override(&"font_color", Palette.TEXT)


func show_code_report() -> void:
	reset.set_locked(false)
	code_report = campaign.end_code_trial(index, code.finish())
	code.say(campaign.save_problem())
	code.editor.mark_line(code_report.line_index())
	var case_to_show := code_report.case_to_show()
	if case_to_show >= level.visible_cases():
		replace_extra_card(case_to_show)
	for card: CaseCard in cases.get_children():
		if code_report.has_result(card.case_index):
			card.show_comparison(code_report.result_text(card.case_index))
		card.show_verdict(verdict_on_code(card.case_index))
	show_code_case(shown_case if case_to_show == CodeReport.NOWHERE else case_to_show)
	show_message(code_report.message(), code_report.is_solved())
	offer_next_level()
	if code_report.is_solved():
		show_voice()
	await get_tree().process_frame
	work.ensure_control_visible(message)


func verdict_on_code(case_index: int) -> CaseCard.Verdict:
	if code_report.is_missed(case_index):
		return CaseCard.Verdict.MISSED
	return CaseCard.Verdict.PASSED if code_report.has_result(case_index) else CaseCard.Verdict.UNTESTED


func forget_code_report() -> void:
	code_report = null
	forget_results()
	for card: CaseCard in cases.get_children():
		card.show_comparison(level.untried_text())
	show_code_case(shown_case)


func add_code_card(case_index: int) -> CaseCard:
	var card := CaseCard.create(case_index, level.code_case_text(case_index), case_group)
	card.pressed.connect(func() -> void: show_code_case(case_index))
	card.show_comparison(level.untried_text())
	cases.add_child(card)
	return card


func show_code_case(case_index: int) -> void:
	for card: CaseCard in cases.get_children():
		card.set_pressed_no_signal(card.case_index == case_index)
	shown_case = case_index
	if not level.speaks():
		list_reader.read_with_picks(level, case_index, code_report)


func run_tests() -> void:
	board_view.drop_wire()
	var report := campaign.test(index, board_view.board, board_view.places())
	board_view.say(campaign.save_problem())
	var first_missed := Report.NO_CASE if report.missed.is_empty() else report.missed[0]
	if first_missed >= level.visible_cases():
		replace_extra_card(first_missed)
	for card: CaseCard in cases.get_children():
		card.show_verdict(verdict_on(card.case_index, report))
	if first_missed != Report.NO_CASE:
		show_case(first_missed)
	show_message(report.message, first_missed == Report.NO_CASE)
	offer_next_level()


func show_message(text: String, is_good: bool) -> void:
	message.text = text
	message.add_theme_color_override(&"font_color", Palette.PASS if is_good else Palette.FAIL)
	sounded.emit(Sounds.Effect.PASSED if is_good else Sounds.Effect.FAILED)


func verdict_on(case_index: int, report: Report) -> CaseCard.Verdict:
	if case_index == report.biggest_miss:
		return CaseCard.Verdict.BIGGEST_MISS
	if report.missed.has(case_index):
		return CaseCard.Verdict.MISSED
	return CaseCard.Verdict.UNTESTED if level.is_tuned() else CaseCard.Verdict.PASSED


func replace_extra_card(case_index: int) -> void:
	if extra_card:
		cases.remove_child(extra_card)
		extra_card.queue_free()
	extra_card = add_code_card(case_index) if level.has_code() else add_card(case_index)


func forget_results() -> void:
	message.text = ""
	for card: CaseCard in cases.get_children():
		card.show_verdict(CaseCard.Verdict.UNTESTED)


func compare_guesses() -> void:
	for card: CaseCard in cases.get_children():
		card.show_comparison(level.comparison_text(board_view.board, card.case_index))


func show_next_hint() -> void:
	var all_hints := level.hints()
	var hint := paragraph_label("%d. %s" % [hints.get_child_count() + 1, all_hints[hints.get_child_count()]])
	hint.accessibility_live = AccessibilityServer.LIVE_POLITE
	hints.add_child(hint)
	hint_button.disabled = hints.get_child_count() == all_hints.size()
	hint_button.text = NO_MORE_HINTS if hint_button.disabled else NEXT_HINT
	await get_tree().process_frame
	brief.ensure_control_visible(hint_button)


func paragraph_label(text: String) -> Label:
	var label := Label.new()
	label.text = text
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return label
