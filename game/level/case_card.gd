class_name CaseCard
extends LockableButton

enum Verdict { UNTESTED, PASSED, MISSED, BIGGEST_MISS }

const LOOKS: Dictionary[Verdict, StringName] = {
	Verdict.UNTESTED: GameTheme.CASE_CARD,
	Verdict.PASSED: GameTheme.PASSED_CASE,
	Verdict.MISSED: GameTheme.MISSED_CASE,
	Verdict.BIGGEST_MISS: GameTheme.MISSED_CASE,
}
const HEADINGS: Dictionary[Verdict, String] = {
	Verdict.UNTESTED: "Case %d",
	Verdict.PASSED: "Case %d: passed",
	Verdict.MISSED: "Case %d: wrong",
	Verdict.BIGGEST_MISS: "Case %d: biggest miss",
}
const HEIGHT := 78.0
const HEIGHT_WITH_COMPARISON := 102.0

var case_index: int
var values_text: String
var comparison_text: String
var verdict := Verdict.UNTESTED


static func create(index: int, values: String, group: ButtonGroup) -> CaseCard:
	var card := CaseCard.new()
	card.case_index = index
	card.values_text = values
	card.toggle_mode = true
	card.button_group = group
	card.alignment = HORIZONTAL_ALIGNMENT_LEFT
	card.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	card.refresh()
	return card


func show_verdict(new_verdict: Verdict) -> void:
	verdict = new_verdict
	refresh()


func show_comparison(new_text: String) -> void:
	comparison_text = new_text
	refresh()


func refresh() -> void:
	theme_type_variation = LOOKS[verdict]
	custom_minimum_size.y = HEIGHT_WITH_COMPARISON if comparison_text else HEIGHT
	var lines := [HEADINGS[verdict] % (case_index + 1), values_text, comparison_text]
	text = "\n".join(lines).strip_edges()
