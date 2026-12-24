class_name Main
extends MarginContainer

const SMALLEST_WINDOW := Vector2i(1040, 600)
const LEVEL_SCENE := preload("res://level/level.tscn")
const ENDING_SCENE := preload("res://ending/ending.tscn")

var levels_folder := "res://levels"
var save_path := "user://progress.toml"
var campaign: Campaign
var level: LevelView
var ending: EndingView

@onready var map: LevelMap = $Map
@onready var sounds: Sounds = $Sounds


func _enter_tree() -> void:
	get_tree().node_added.connect(tell_screen_reader_when_hidden)


func _ready() -> void:
	theme = GameTheme.build()
	get_window().min_size = SMALLEST_WINDOW
	campaign = open_campaign()
	sounds.open(save_path.get_base_dir().path_join(SoundSettings.FILE_NAME))
	map.level_chosen.connect(open_level)
	map.open(campaign, sounds)


func tell_screen_reader_when_hidden(node: Node) -> void:
	if node is CanvasItem and not node.visibility_changed.is_connected(node.queue_accessibility_update):
		node.visibility_changed.connect(node.queue_accessibility_update)


func open_campaign() -> Campaign:
	var file_names := PackedStringArray()
	var texts := PackedStringArray()
	for file_name in DirAccess.get_files_at(levels_folder):
		if file_name.get_extension() == "toml":
			file_names.append(file_name)
			texts.append(FileAccess.get_file_as_string(levels_folder.path_join(file_name)))
	return Campaign.open(ProjectSettings.globalize_path(save_path), file_names, texts)


func open_level(index: int) -> void:
	var hide_focus := is_focus_hidden()
	close_screen()
	map.hide()
	level = LEVEL_SCENE.instantiate()
	add_child(level)
	level.left.connect(show_map.bind(index))
	level.level_requested.connect(open_level)
	level.ending_requested.connect(show_ending)
	level.sounded.connect(sounds.play)
	level.open(campaign, index)
	level.brief.grab_focus(hide_focus)


func show_ending(index: int) -> void:
	var hide_focus := is_focus_hidden()
	close_screen()
	ending = ENDING_SCENE.instantiate()
	add_child(ending)
	ending.left.connect(show_map.bind(index))
	ending.level_requested.connect(open_level)
	ending.letter_said.connect(sounds.say_letter)
	ending.open(campaign, index, hide_focus)


func show_map(index: int) -> void:
	var hide_focus := is_focus_hidden()
	close_screen()
	map.refresh()
	map.show()
	map.focus_level(index, hide_focus)


func close_screen() -> void:
	for screen: Control in [level, ending]:
		if screen:
			screen.hide()
			screen.queue_free()
	level = null
	ending = null


func is_focus_hidden() -> bool:
	var focused := get_viewport().gui_get_focus_owner()
	return focused == null or not focused.has_focus(true)
