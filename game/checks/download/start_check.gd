extends Node


func _ready() -> void:
	var folder: String = get_script().resource_path.get_base_dir()
	var play_download := folder.path_join("play_download.gd")
	if not ClassDB.class_exists(&"Campaign"):
		give_up("the Rust library did not load, so Campaign is missing")
		return
	var script: GDScript = load(play_download)
	if not script or not script.can_instantiate():
		give_up("%s has a mistake" % play_download)
		return
	add_child(script.new())


func give_up(reason: String) -> void:
	printerr("Download check failed: %s" % reason)
	get_tree().quit(1)
