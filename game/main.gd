extends MarginContainer

const SMALLEST_WINDOW := Vector2i(960, 600)
const FIRST_LEVEL := "res://levels/2-04.toml"

@onready var level: LevelView = $Level


func _ready() -> void:
	theme = GameTheme.build()
	get_window().min_size = SMALLEST_WINDOW
	level.open(FIRST_LEVEL)
