class_name LevelView
extends HBoxContainer

signal left
signal level_requested(index: int)

const BOARD_SCENE := preload("res://board/board.tscn")
const NO_CASE := -1
const FIRST_HINT := "Show a hint"
const NEXT_HINT := "Show the next hint"
const NO_MORE_HINTS := "No more hints"

var campaign: Campaign
var index: int
var level: Level
var extra_card: CaseCard
var case_group := ButtonGroup.new()
var opened_part: BuiltView
var opened_board: BoardView

@onready var brief: Brief = %Brief
@onready var map_button: Button = %MapButton
@onready var title: Label = %Title
@onready var story: VBoxContainer = %Story
@onready var goal: Label = %Goal
@onready var hints: VBoxContainer = %Hints
@onready var hint_button: Button = %HintButton
@onready var reset: ConfirmButton = %ResetLevel
@onready var work: VBoxContainer = %Work
@onready var board_view: BoardView = %Board
@onready var cases: HBoxContainer = %Cases
@onready var message: Label = %Message
@onready var run_button: Button = %RunButton
@onready var next_button: Button = %NextButton
@onready var inside: VBoxContainer = %Inside
@onready var inside_caption: Label = %InsideCaption
@onready var close_button: Button = %CloseInside
@onready var problem: Label = %Problem


func _ready() -> void:
	hint_button.text = FIRST_HINT
	hint_button.pressed.connect(show_next_hint)
	run_button.pressed.connect(run_tests)
	map_button.pressed.connect(left.emit)
	next_button.pressed.connect(func() -> void: level_requested.emit(index + 1))
	reset.confirmed.connect(start_over)
	reset.question_shown.connect(brief.ensure_control_visible)
	board_view.changed.connect(forget_results)
	board_view.changed.connect(compare_guesses)
	board_view.settled.connect(keep_board)
	board_view.opening_requested.connect(look_inside)
	close_button.pressed.connect(close_inside)


func open(for_campaign: Campaign, at_index: int) -> void:
	campaign = for_campaign
	index = at_index
	var mistake := campaign.problem(index)
	if mistake:
		show_problem(mistake)
	else:
		start()


func show_problem(text: String) -> void:
	title.text = "Level %s" % campaign.label(index)
	goal.hide()
	hint_button.hide()
	reset.hide()
	work.hide()
	problem.text = text
	problem.show()


func start() -> void:
	level = campaign.level(index)
	title.text = "%s %s" % [campaign.label(index), level.title()]
	goal.text = level.goal()
	for paragraph in level.story():
		story.add_child(paragraph_label(paragraph))
	board_view.open(level, campaign.parts_for(index), campaign.board(index), campaign.places(index))
	for case_index in level.visible_cases():
		add_card(case_index)
	show_case(0)
	offer_next_level()


func start_over() -> void:
	campaign.reset_level(index)
	if campaign.save_problem():
		if opened_board:
			close_inside()
		board_view.say(campaign.save_problem())
	else:
		level_requested.emit(index)


func keep_board() -> void:
	campaign.keep_board(index, board_view.board, board_view.places())
	board_view.say(campaign.save_problem())


func look_inside(part: BuiltView) -> void:
	board_view.drop_wire()
	var contents := campaign.look_inside(board_view.board, part.node_id)
	if contents.refusal:
		board_view.say(contents.refusal)
		return
	var hide_focus := not part.open_button.has_focus(true)
	opened_part = part
	opened_board = BOARD_SCENE.instantiate()
	opened_board.size_flags_vertical = Control.SIZE_EXPAND_FILL
	inside.add_child(opened_board)
	opened_board.open_for_looking(contents.level, contents.board, contents.places)
	inside_caption.text = contents.caption
	work.hide()
	inside.show()
	close_button.grab_focus(hide_focus)


func close_inside() -> void:
	var hide_focus := not close_button.has_focus(true)
	inside.hide()
	opened_board.queue_free()
	opened_board = null
	work.show()
	opened_part.open_button.grab_focus(hide_focus)


func _unhandled_key_input(event: InputEvent) -> void:
	if opened_board and event.is_action_pressed(&"ui_cancel"):
		get_viewport().set_input_as_handled()
		close_inside()


func offer_next_level() -> void:
	next_button.visible = campaign.is_open(index + 1)
	run_button.theme_type_variation = &"" if next_button.visible else GameTheme.PRIMARY_BUTTON


func add_card(case_index: int) -> CaseCard:
	var card := CaseCard.create(case_index, level.case_text(case_index), case_group)
	card.pressed.connect(func() -> void: show_case(case_index))
	card.show_comparison(level.comparison_text(board_view.board, case_index))
	cases.add_child(card)
	return card


func show_case(case_index: int) -> void:
	for card: CaseCard in cases.get_children():
		card.set_pressed_no_signal(card.case_index == case_index)
	level.show_case(board_view.board, case_index)
	board_view.refresh()


func run_tests() -> void:
	board_view.drop_wire()
	var report := campaign.test(index, board_view.board, board_view.places())
	board_view.say(campaign.save_problem())
	var first_missed := NO_CASE if report.missed.is_empty() else report.missed[0]
	if first_missed >= level.visible_cases():
		replace_extra_card(first_missed)
	for card: CaseCard in cases.get_children():
		var is_missed := report.missed.has(card.case_index)
		card.show_verdict(CaseCard.Verdict.MISSED if is_missed else CaseCard.Verdict.PASSED)
	if first_missed != NO_CASE:
		show_case(first_missed)
	message.text = report.message
	message.add_theme_color_override(
		&"font_color", Palette.PASS if first_missed == NO_CASE else Palette.FAIL
	)
	offer_next_level()


func replace_extra_card(case_index: int) -> void:
	if extra_card:
		cases.remove_child(extra_card)
		extra_card.queue_free()
	extra_card = add_card(case_index)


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
