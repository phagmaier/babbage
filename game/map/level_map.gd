class_name LevelMap
extends ScrollContainer

signal level_chosen(index: int)

const CHAPTERS: Dictionary[int, String] = {
	1: "Chapter 1: Prediction machine",
	2: "Chapter 2: Learning",
	3: "Chapter 3: Guessing the next letter",
}

var campaign: Campaign
var sounds: Sounds
var cards: Array[LevelCard] = []

@onready var volume: VolumeControl = %Volume
@onready var notice: Label = %Notice
@onready var chapters: VBoxContainer = %Chapters
@onready var portrait: BabbagePortrait = %Portrait
@onready var toolbox: VBoxContainer = %Toolbox
@onready var part_names: HFlowContainer = %PartNames
@onready var reset: ConfirmButton = %ResetEverything


func _ready() -> void:
	reset.confirmed.connect(reset_everything)
	reset.question_shown.connect(ensure_control_visible)
	volume.settled.connect(show_notice)


func open(for_campaign: Campaign, for_sounds: Sounds) -> void:
	campaign = for_campaign
	sounds = for_sounds
	volume.open(sounds)
	refresh()


func refresh() -> void:
	show_notice()
	portrait.show_progress(campaign)
	cards.clear()
	empty(chapters)
	var grid: CardGrid = null
	var next := next_level()
	for index in campaign.level_count():
		var chapter := campaign.chapter(index)
		if index == 0 or chapter != campaign.chapter(index - 1):
			grid = add_chapter(chapter)
		var card := LevelCard.create(campaign, index, index == next)
		card.pressed.connect(func() -> void: level_chosen.emit(index))
		grid.add_child(card)
		cards.append(card)
	show_toolbox()


func next_level() -> int:
	for index in campaign.level_count():
		var is_optional := campaign.is_skipped(index) or campaign.skipped_labels(index)
		if campaign.is_open(index) and not campaign.is_solved(index) and not is_optional:
			return Campaign.NO_LEVEL if campaign.problem(index) else index
	return Campaign.NO_LEVEL


func show_toolbox() -> void:
	empty(part_names)
	for title in campaign.toolbox_titles():
		var part_name := Label.new()
		part_name.text = title
		part_name.theme_type_variation = GameTheme.PART_NAME
		part_names.add_child(part_name)
	toolbox.visible = part_names.get_child_count() > 0


func empty(container: Container) -> void:
	for shown in container.get_children():
		container.remove_child(shown)
		shown.queue_free()


func add_chapter(chapter: int) -> CardGrid:
	var heading := Label.new()
	heading.text = CHAPTERS.get(chapter, "Chapter %d" % chapter)
	heading.theme_type_variation = GameTheme.HEADING
	chapters.add_child(heading)
	var grid := CardGrid.new()
	chapters.add_child(grid)
	return grid


func focus_level(index: int, hide_focus: bool) -> void:
	var card := cards[index]
	(card if not card.disabled else cards[0]).grab_focus(hide_focus)


func show_notice() -> void:
	var notices := [campaign.notice(), campaign.save_problem(), sounds.settings.save_problem]
	notice.text = "\n".join(notices.filter(func(text: String) -> bool: return not text.is_empty()))
	notice.visible = not notice.text.is_empty()


func reset_everything() -> void:
	campaign.reset_everything()
	refresh()
