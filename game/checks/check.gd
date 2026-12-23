extends SceneTree

const EXPECTED_TEXT := "3 × 4 = 12"


func _initialize() -> void:
	if not ClassDB.class_exists(&"Machine"):
		fail("the Rust library did not load, so Machine is missing")
		return
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	var shown: String = main.get_node("Guess").text
	if shown != EXPECTED_TEXT:
		fail("the window shows \"%s\" instead of \"%s\"" % [shown, EXPECTED_TEXT])
		return
	print("Game check passed: ", shown)
	quit(0)


func fail(reason: String) -> void:
	printerr("Game check failed: ", reason)
	quit(1)
