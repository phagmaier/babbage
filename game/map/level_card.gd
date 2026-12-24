class_name LevelCard
extends LockableButton

const EXTENT := Vector2(224, 78)
const PLAY_NEXT := "Play next"


static func create(campaign: Campaign, index: int, is_next: bool) -> LevelCard:
	var card := LevelCard.new()
	var is_open := campaign.is_open(index)
	card.text = "%s\n%s" % [campaign.heading(index), PLAY_NEXT if is_next else state(campaign, index)]
	card.disabled = not is_open
	card.focus_mode = Control.FOCUS_ALL if is_open else Control.FOCUS_NONE
	if is_next:
		card.theme_type_variation = GameTheme.NEXT_CARD
	else:
		card.theme_type_variation = (
			GameTheme.PASSED_CASE if campaign.is_solved(index) else GameTheme.CASE_CARD
		)
	card.alignment = HORIZONTAL_ALIGNMENT_LEFT
	card.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	card.custom_minimum_size = EXTENT
	return card


static func state(campaign: Campaign, index: int) -> String:
	if not campaign.is_open(index):
		return "Locked: solve %s first" % campaign.label_before(index)
	if campaign.problem(index):
		return "The level file has a mistake"
	var skipped := campaign.skipped_labels(index)
	if skipped:
		return "Passed" if campaign.is_solved(index) else "Optional: skips %s" % skipped
	if campaign.is_solved(index):
		return "Solved"
	return "Skipped, ready to play" if campaign.is_skipped(index) else "Ready to play"
