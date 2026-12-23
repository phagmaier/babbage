extends MarginContainer

const SMALLEST_WINDOW := Vector2i(960, 600)

@onready var board: BoardView = $Board


func _ready() -> void:
	theme = GameTheme.build()
	get_window().min_size = SMALLEST_WINDOW
	board.offer_part("multiply")
	board.offer_part("add")
	board.add_input("a", 3, false)
	board.add_input("b", 5, false)
	board.add_input("incoming blame", 2, true)
	board.add_output("blame for a")
	board.add_output("blame for b")
