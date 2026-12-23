class_name LevelCard
extends Button

const EXTENT := Vector2(232, 78)


static func create(campaign: Campaign, index: int) -> LevelCard:
	var card := LevelCard.new()
	var is_open := campaign.is_open(index)
	card.text = "%s\n%s" % [heading(campaign, index), state(campaign, index)]
	card.disabled = not is_open
	card.focus_mode = Control.FOCUS_ALL if is_open else Control.FOCUS_NONE
	card.theme_type_variation = (
		GameTheme.PASSED_CASE if campaign.is_solved(index) else GameTheme.CASE_CARD
	)
	card.alignment = HORIZONTAL_ALIGNMENT_LEFT
	card.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	card.custom_minimum_size = EXTENT
	return card


static func heading(campaign: Campaign, index: int) -> String:
	if campaign.problem(index):
		return campaign.label(index)
	return "%s %s" % [campaign.label(index), campaign.level(index).title()]


static func state(campaign: Campaign, index: int) -> String:
	if not campaign.is_open(index):
		return "Locked: solve %s first" % campaign.label(index - 1)
	if campaign.problem(index):
		return "The level file has a mistake"
	return "Solved" if campaign.is_solved(index) else "Ready to play"
