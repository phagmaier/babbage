class_name LevelView
extends HBoxContainer

const NO_CASE := -1
const FIRST_HINT := "Show a hint"
const NEXT_HINT := "Show the next hint"
const NO_MORE_HINTS := "No more hints"

var level: Level
var extra_card: CaseCard
var case_group := ButtonGroup.new()

@onready var brief: Brief = %Brief
@onready var title: Label = %Title
@onready var story: VBoxContainer = %Story
@onready var goal: Label = %Goal
@onready var hints: VBoxContainer = %Hints
@onready var hint_button: Button = %HintButton
@onready var work: VBoxContainer = %Work
@onready var board_view: BoardView = %Board
@onready var cases: HBoxContainer = %Cases
@onready var message: Label = %Message
@onready var run_button: Button = %RunButton
@onready var problem: Label = %Problem


func _ready() -> void:
	hint_button.text = FIRST_HINT
	hint_button.pressed.connect(show_next_hint)
	run_button.pressed.connect(run_tests)
	board_view.wiring_changed.connect(forget_results)


func open(path: String) -> void:
	var text := FileAccess.get_file_as_string(path)
	var failure := FileAccess.get_open_error()
	if failure == OK:
		read(path.get_file(), text)
	else:
		show_problem("The level file %s could not be opened: %s." % [path.get_file(), error_string(failure)])


func read(file_name: String, text: String) -> void:
	var file := LevelFile.read(file_name, text)
	if file.problem:
		show_problem(file.problem)
	else:
		start(file.level)


func show_problem(text: String) -> void:
	brief.hide()
	work.hide()
	problem.text = text
	problem.show()


func start(new_level: Level) -> void:
	level = new_level
	title.text = level.title()
	goal.text = level.goal()
	for paragraph in level.story():
		story.add_child(paragraph_label(paragraph))
	board_view.open(level)
	for index in level.visible_cases():
		add_card(index)
	show_case(0)


func add_card(index: int) -> CaseCard:
	var card := CaseCard.create(index, level.case_text(index), case_group)
	card.pressed.connect(func() -> void: show_case(index))
	cases.add_child(card)
	return card


func show_case(index: int) -> void:
	for card: CaseCard in cases.get_children():
		card.set_pressed_no_signal(card.case_index == index)
	level.show_case(board_view.board, index)
	board_view.refresh()


func run_tests() -> void:
	board_view.drop_wire()
	board_view.say("")
	var report := level.test(board_view.board)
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


func replace_extra_card(index: int) -> void:
	if extra_card:
		cases.remove_child(extra_card)
		extra_card.queue_free()
	extra_card = add_card(index)


func forget_results() -> void:
	message.text = ""
	for card: CaseCard in cases.get_children():
		card.show_verdict(CaseCard.Verdict.UNTESTED)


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
