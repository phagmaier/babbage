class_name LevelMap
extends ScrollContainer

signal level_chosen(index: int)

const CHAPTERS: Dictionary[int, String] = {
	1: "Chapter 1: Prediction machine",
	2: "Chapter 2: Learning",
	3: "Chapter 3: Guessing the next letter",
}
const CARD_GAP := 16

var campaign: Campaign
var sounds: Sounds
var cards: Array[LevelCard] = []

@onready var volume: VolumeControl = %Volume
@onready var notice: Label = %Notice
@onready var chapters: VBoxContainer = %Chapters
@onready var toolbox: Label = %Toolbox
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
	cards.clear()
	for shown in chapters.get_children():
		chapters.remove_child(shown)
		shown.queue_free()
	var row: HFlowContainer = null
	for index in campaign.level_count():
		var chapter := campaign.chapter(index)
		if index == 0 or chapter != campaign.chapter(index - 1):
			row = add_chapter(chapter)
		var card := LevelCard.create(campaign, index)
		card.pressed.connect(func() -> void: level_chosen.emit(index))
		row.add_child(card)
		cards.append(card)
	var titles := campaign.toolbox_titles()
	toolbox.visible = not titles.is_empty()
	toolbox.text = "Your toolbox: %s" % ", ".join(titles)


func add_chapter(chapter: int) -> HFlowContainer:
	var heading := Label.new()
	heading.text = CHAPTERS.get(chapter, "Chapter %d" % chapter)
	heading.theme_type_variation = GameTheme.HEADING
	chapters.add_child(heading)
	var row := HFlowContainer.new()
	row.add_theme_constant_override(&"h_separation", CARD_GAP)
	row.add_theme_constant_override(&"v_separation", CARD_GAP)
	chapters.add_child(row)
	return row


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
