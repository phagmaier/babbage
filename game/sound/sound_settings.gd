class_name SoundSettings

const FILE_NAME := "settings.json"
const USUAL_VOLUME := 0.7
const COULD_NOT_BE_SAVED := "The sound settings could not be saved, so they last until you close the game."

var path: String
var volume := USUAL_VOLUME
var is_muted := false
var save_problem := ""


static func load_from(settings_path: String) -> SoundSettings:
	var settings := SoundSettings.new()
	settings.path = settings_path
	var reader := JSON.new()
	if reader.parse(FileAccess.get_file_as_string(settings_path)) == OK and reader.data is Dictionary:
		settings.take(reader.data)
	return settings


func take(saved: Dictionary) -> void:
	if saved.get("volume") is float:
		volume = clampf(saved.volume, 0, 1)
	if saved.get("is_muted") is bool:
		is_muted = saved.is_muted


func save() -> void:
	var file := FileAccess.open(path, FileAccess.WRITE)
	var is_saved := (
		file != null and file.store_string(JSON.stringify({"volume": volume, "is_muted": is_muted}))
	)
	save_problem = "" if is_saved else COULD_NOT_BE_SAVED
