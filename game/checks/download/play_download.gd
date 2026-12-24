extends Node

const Player := preload("../player.gd")
const Errors := preload("../error_counter.gd")
const LEVELS := "res://levels"
const DESKTOP_WINDOW := Vector2i(1920, 1010)
const NAME_MODEL := 1
const LONGEST_TRAINING_IN_SECONDS := 60.0
const PICTURE_FOLDER := "BABBAGE_PICTURES"
const BOARDS_IN_OLD_SAVE := 29
const PLACES_IN_OLD_SAVE: PackedVector2Array = [
	Vector2(192, 56), Vector2(443.54266, 203), Vector2(476, 203), Vector2(16, 203), Vector2(246, 203)
]

var expected_levels := (get_script() as GDScript).resource_path.get_base_dir().path_join(
	"../../levels").simplify_path()
var player: Player
var main: Main
var level: LevelView
var board: BoardView
var failures := 0
var errors := Errors.new()


func _ready() -> void:
	OS.add_logger(errors)
	player = Player.new(get_tree().root)
	await wait_two_frames()
	main = get_tree().current_scene
	var visit := OS.get_cmdline_user_args()[0]
	await call(visit)
	expect("nothing went wrong while saving", main.campaign.save_problem(), "")
	await save_picture(visit)
	expect("nothing reports an error while playing", errors.count, 0)
	if failures == 0:
		print("Download check passed: %s" % visit)
	get_tree().quit(mini(failures, 1))


func first_visit() -> void:
	var expected_files := DirAccess.get_files_at(expected_levels)
	expect("the download has every level file", DirAccess.get_files_at(LEVELS), expected_files)
	for file_name in expected_files:
		expect("%s is up to date" % file_name,
			FileAccess.get_file_as_string(LEVELS.path_join(file_name))
			== FileAccess.get_file_as_string(expected_levels.path_join(file_name)), true)
	var stages := range(main.campaign.level_count())
	var challenges := stages.filter(
		func(index: int) -> bool: return not main.campaign.skipped_labels(index).is_empty())
	expect("the map lists every level and challenge", main.map.cards.size(), expected_files.size())
	expect("no level file has a mistake", stages.filter(
		func(index: int) -> bool: return not main.campaign.problem(index).is_empty()), [])
	expect("a new game starts without a notice", main.map.notice.text, "")
	print("%d levels and %d challenges" % [stages.size() - challenges.size(), challenges.size()])

	await choose_level(0)
	var dial: DialView = add_part("Dial")
	var product := add_part("Multiply ×")
	connect_views(board.inputs.get_child(0), product)
	connect_views(dial, product, 1)
	connect_views(product, board.outputs.get_child(0))
	type_into(dial.dials[0].field, "2.5")
	player.click(player.center(level.run_button))
	expect("the first level passes", level.message.text.begins_with("All 24 cases pass"), true)


func second_visit() -> void:
	expect("the solved level is still solved", main.map.cards[0].text, "1.1 One dial\nSolved")
	expect("the next level is still open", main.campaign.is_open(1), true)
	await choose_level(0)
	expect("the machine is still on the board", board.parts.get_child_count(), 2)

	var saved := FileAccess.get_file_as_string(main.save_path)
	var output := []
	var options := ["--audio-driver", "Dummy", "--", "visit_while_open"]
	var exit_code := OS.execute(OS.get_executable_path(), options, output, true)
	print("The second copy said:\n%s" % "".join(output))
	expect("a second copy opens beside this one", exit_code, 0)
	expect("a second copy saves nothing", FileAccess.get_file_as_string(main.save_path), saved)
	add_part("Dial")
	expect("this copy still saves", FileAccess.get_file_as_string(main.save_path) != saved, true)


func visit_while_open() -> void:
	expect("the second copy says it won't save",
		main.map.notice.text.begins_with("Babbage is already open in another window."), true)
	expect("the second copy shows the progress", main.map.cards[0].text, "1.1 One dial\nSolved")
	await choose_level(0)
	add_part("Dial")
	expect("the second copy can be played", board.parts.get_child_count(), 3)


func damaged_visit() -> void:
	var kept := ProjectSettings.globalize_path("user://progress.damaged-1.toml")
	if OS.get_name() == "Windows":
		kept = kept.replace("/", "\\")
	expect("the map says where the damaged save is", main.map.notice.text,
		"Your saved progress is damaged or from another version of the game, so you are starting "
		+ "from the beginning. The old save is kept at %s" % kept)
	expect("the game starts over", main.campaign.is_solved(0), false)


func training_visit() -> void:
	await open_name_training()
	var source: NodeView = board.inputs.get_child(0)
	for title: String in ["Context input", "Hidden layer", "Bend", "Score layer", "Softmax"]:
		var part := add_part(title)
		connect_views(source, part)
		source = part
	connect_views(source, board.outputs.get_child(0))
	var panel := level.training_panel
	player.click(player.center(panel.next_seed_button))
	type_into(panel.step_size, "2")
	type_into(panel.rounds, "700")
	var started := Time.get_ticks_msec()
	player.click(player.center(level.run_button))
	expect("training starts", panel.is_training(), true)
	while panel.is_training():
		await get_tree().process_frame
	var seconds := (Time.get_ticks_msec() - started) / 1000.0
	print("3.10 trained for %.1f s. %s" % [seconds, level.average_error.text])
	expect("training passes 3.10", main.campaign.is_solved(NAME_MODEL), true)
	expect("training takes less than a minute", seconds < LONGEST_TRAINING_IN_SECONDS, true)


func old_save_visit() -> void:
	expect("an old save opens without a notice", main.map.notice.text, "")
	var places: Dictionary[int, PackedVector2Array] = {0: PLACES_IN_OLD_SAVE}
	var boards := 0
	for index in main.campaign.level_count():
		var is_challenge := not main.campaign.skipped_labels(index).is_empty()
		expect("%s is as solved as before" % main.campaign.heading(index),
			main.campaign.is_solved(index), not is_challenge)
		main.open_level(index)
		await wait_two_frames()
		board = main.level.board_view
		if board.visible:
			boards += 1
			expect("no part of %s has moved" % main.campaign.heading(index), board.places(),
				places.get(index, main.campaign.places(index)))
	expect("the old save has boards to look at", boards, BOARDS_IN_OLD_SAVE)


func open_name_training() -> void:
	var folder := DirAccess.create_temp("babbage-download")
	var texts: Dictionary[String, String] = {
		"2-08.toml": FileAccess.get_file_as_string(LEVELS.path_join("2-08.toml")),
		"3-10.toml": FileAccess.get_file_as_string(LEVELS.path_join("3-10.toml")).replace(
			"parts = [", 'parts = ["bend", "softmax", '),
	}
	for file_name in texts:
		var file := FileAccess.open(folder.get_current_dir().path_join(file_name), FileAccess.WRITE)
		file.store_string(texts[file_name])
		file.close()
	main.queue_free()
	await get_tree().process_frame
	get_window().size = DESKTOP_WINDOW
	main = load("res://main.tscn").instantiate()
	main.levels_folder = folder.get_current_dir()
	main.save_path = folder.get_current_dir().path_join("progress.toml")
	get_tree().root.add_child(main)
	main.campaign.run_loop(0, PackedStringArray(["guess", "blame", "turn", "clear"]))
	main.map.refresh()
	await wait_two_frames()
	await choose_level(NAME_MODEL)


func save_picture(visit: String) -> void:
	var folder := OS.get_environment(PICTURE_FOLDER)
	if folder.is_empty():
		return
	await RenderingServer.frame_post_draw
	var path := folder.path_join("%s.png" % visit)
	expect("%s can be saved" % path, get_tree().root.get_texture().get_image().save_png(path), OK)


func choose_level(index: int) -> void:
	player.click(player.center(main.map.cards[index]))
	await wait_two_frames()
	level = main.level
	board = level.board_view


func add_part(title: String) -> PartView:
	for button: Button in board.toolbox.row_buttons:
		if button.text == title:
			player.click(player.center(button))
			return board.parts.get_child(-1)
	expect("%s is offered" % title, false, true)
	return null


func connect_views(source: NodeView, target: NodeView, slot := 0) -> void:
	player.drag(player.center(source.output_ports[0]), player.center(target.input_ports[slot]))


func type_into(field: NumberField, text: String) -> void:
	player.tab_to(field)
	player.type(text)
	player.press(KEY_ENTER)


func wait_two_frames() -> void:
	await get_tree().process_frame
	await get_tree().process_frame


func expect(what: String, actual: Variant, expected: Variant) -> void:
	if actual != expected:
		failures += 1
		printerr("Download check failed: %s. Expected %s, got %s." % [what, expected, actual])
