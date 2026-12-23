class_name CaseCard
extends Button

enum Verdict { UNTESTED, PASSED, MISSED }

const LOOKS: Dictionary[Verdict, StringName] = {
	Verdict.UNTESTED: GameTheme.CASE_CARD,
	Verdict.PASSED: GameTheme.PASSED_CASE,
	Verdict.MISSED: GameTheme.MISSED_CASE,
}
const HEADINGS: Dictionary[Verdict, String] = {
	Verdict.UNTESTED: "Case %d",
	Verdict.PASSED: "Case %d: passed",
	Verdict.MISSED: "Case %d: wrong",
}
const HEIGHT := 78.0

var case_index: int
var values_text: String


static func create(index: int, values: String, group: ButtonGroup) -> CaseCard:
	var card := CaseCard.new()
	card.case_index = index
	card.values_text = values
	card.toggle_mode = true
	card.button_group = group
	card.alignment = HORIZONTAL_ALIGNMENT_LEFT
	card.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	card.custom_minimum_size.y = HEIGHT
	card.show_verdict(Verdict.UNTESTED)
	return card


func show_verdict(verdict: Verdict) -> void:
	theme_type_variation = LOOKS[verdict]
	text = "%s\n%s" % [HEADINGS[verdict] % (case_index + 1), values_text]
