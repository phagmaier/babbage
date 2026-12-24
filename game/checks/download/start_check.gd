extends Node

const PLAY_DOWNLOAD := "/checks/download/play_download.gd"


func _ready() -> void:
	if not ClassDB.class_exists(&"Campaign"):
		give_up("the Rust library did not load, so Campaign is missing")
		return
	var script: GDScript = load(PLAY_DOWNLOAD)
	if not script or not script.can_instantiate():
		give_up("%s has a mistake" % PLAY_DOWNLOAD)
		return
	add_child(script.new())


func give_up(reason: String) -> void:
	printerr("Download check failed: %s" % reason)
	get_tree().quit(1)
