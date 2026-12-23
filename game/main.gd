class_name Main
extends MarginContainer

const SMALLEST_WINDOW := Vector2i(960, 600)
const LEVEL_SCENE := preload("res://level/level.tscn")

var levels_folder := "res://levels"
var save_path := "user://progress.toml"
var campaign: Campaign
var level: LevelView

@onready var map: LevelMap = $Map


func _ready() -> void:
	theme = GameTheme.build()
	get_window().min_size = SMALLEST_WINDOW
	campaign = open_campaign()
	map.level_chosen.connect(open_level)
	map.open(campaign)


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
	close_level()
	map.hide()
	level = LEVEL_SCENE.instantiate()
	add_child(level)
	level.left.connect(show_map)
	level.level_requested.connect(open_level)
	level.open(campaign, index)
	level.brief.grab_focus(hide_focus)


func show_map() -> void:
	var hide_focus := is_focus_hidden()
	var index := level.index
	close_level()
	map.refresh()
	map.show()
	map.focus_level(index, hide_focus)


func close_level() -> void:
	if level:
		level.hide()
		level.queue_free()
		level = null


func is_focus_hidden() -> bool:
	var focused := get_viewport().gui_get_focus_owner()
	return focused == null or not focused.has_focus(true)
