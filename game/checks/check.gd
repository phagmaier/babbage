extends SceneTree

const LEVEL := "res://levels/2-04.toml"
const ROOMY_WINDOW := Vector2(1280, 720)

var player: CheckPlayer
var main: Main
var level: LevelView
var board: BoardView
var failures := 0
var errors := ErrorCounter.new()
var scratch := DirAccess.create_temp("babbage-check")
var games_started := 0


func _initialize() -> void:
	if not ClassDB.class_exists(&"Board"):
		printerr("Game check failed: the Rust library did not load, so Board is missing")
		quit(1)
		return
	OS.add_logger(errors)
	player = CheckPlayer.new(root)
	await check_turning_dials()
	await check_typing_dials()
	await check_head_start()
	await check_mouse()
	await check_keyboard()
	await check_solving()
	await check_unseen_case()
	await check_hints()
	await check_broken_files()
	await check_progress()
	await check_resets()
	await check_failed_save()
	await check_damaged_save()
	expect("nothing reports an error while playing", errors.count, 0)
	if failures == 0:
		print("Game check passed")
	quit(mini(failures, 1))


func check_turning_dials() -> void:
	await open_first_levels()
	expect("the first level opens first", level.title.text, "1.1 One dial")
	expect("answers are visible before wiring", card(3).text.ends_with("answer 25\nguess –"), true)
	var dial: DialView = add_with_mouse(0)
	var product := add_with_mouse(1)
	drag_wire(input_view(0), product.input_ports[0])
	drag_wire(dial, product.input_ports[1])
	drag_wire(product, output_view(0).input_ports[0])
	expect("a new dial starts at zero", guesses(), ["0", "0", "0", "0"])

	var place := dial.position
	var grip := player.center(dial.knob)
	player.move_mouse(grip)
	player.set_button(grip, true)
	player.move_mouse(grip + Vector2(0, -80), true)
	expect("every guess follows the dial while it turns", guesses(), ["4", "8", "14", "20"])
	expect("the turned value travels the wires", output_view(0).value_label.text, "4")
	expect("a half-turned dial is not saved yet", main.campaign.board(0).setting_of(dial.node_id), 0.0)
	player.set_button(grip + Vector2(0, -80), false)
	expect("letting go saves the dial", main.campaign.board(0).setting_of(dial.node_id), 2.0)
	expect("turning a dial does not move its part", dial.position, place)

	player.click(player.center(level.run_button))
	expect("a wrong setting names the case and the distance", level.message.text,
		"Case 1: the answer is 5, but your guess is 4. That is 1 too low.")
	reach(dial.knob)
	player.press(KEY_PAGEUP)
	expect("Page Up turns by one", dial.field.text, "3")
	expect("turning a dial clears the last result", level.message.text, "")
	player.press(KEY_DOWN)
	player.press(KEY_LEFT)
	player.press(KEY_UP, true)
	expect("arrow keys turn in small steps", dial.field.text, "2.81")
	expect("arrow keys leave the part in place", dial.position, place)
	expect("arrow keys save the dial", main.campaign.board(0).setting_of(dial.node_id), 2.81)
	player.drag(grip, grip + Vector2(0, -2000))
	expect("a dial stops at its limit", dial.field.text, "10")


func check_typing_dials() -> void:
	await open_first_levels()
	var dial: DialView = add_with_mouse(0)
	var product := add_with_mouse(1)
	drag_wire(input_view(0), product.input_ports[0])
	drag_wire(dial, product.input_ports[1])
	drag_wire(product, output_view(0).input_ports[0])

	reach(dial.field)
	player.type("-2.5")
	player.press(KEY_ENTER)
	expect("a typed number turns the dial", guesses(), ["−5", "−10", "−17.5", "−25"])
	player.type("25")
	player.press(KEY_ENTER)
	expect("a number out of reach is refused with a reason", board.status.text,
		"A dial only goes from −10 to 10.")
	expect("a refused number changes nothing", dial.field.text, "−2.5")
	player.type("x")
	player.press(KEY_ESCAPE)
	expect("Escape restores the number", dial.field.text, "−2.5")
	player.press(KEY_BACKSPACE)
	player.press(KEY_ESCAPE)
	player.press(KEY_ESCAPE)
	player.press(KEY_BACKSPACE)
	expect("Backspace in the number keeps the part", board.parts.get_child_count(), 2)

	player.click(player.center(dial.field))
	for key: Key in [KEY_END, KEY_BACKSPACE, KEY_BACKSPACE, KEY_BACKSPACE, KEY_BACKSPACE]:
		player.press(key)
	player.type("2.5")
	player.click(player.center(level.run_button))
	expect("a number still being typed counts when tests run", level.message.text.begins_with(
		"All 24 cases pass"), true)
	expect("solving unlocks the dial", level.message.text.contains("Dial is now in your toolbox"), true)
	await restart()
	await choose_level(0)
	expect("a dial survives a restart", guesses(), ["5", "10", "17.5", "25"])


func check_head_start() -> void:
	player.click(player.center(level.next_button))
	await enter_level()
	expect("the second level opens next", level.title.text, "1.2 A head start")
	var titles := board.part_buttons.get_children().map(func(button: Button) -> String: return button.text)
	expect("the second level offers the unlocked parts", titles, ["Add +", "Dial", "Multiply ×"])
	var speed: DialView = add_with_mouse(1)
	var product := add_with_mouse(2)
	var sum := add_with_mouse(0)
	drag_wire(input_view(0), product.input_ports[0])
	drag_wire(speed, product.input_ports[1])
	drag_wire(product, sum.input_ports[0])
	drag_wire(sum, output_view(0).input_ports[0])
	player.press(KEY_TAB)
	reach(board.part_buttons.get_child(1))
	player.press(KEY_ENTER)
	var start: DialView = board.parts.get_child(3)
	key_wire(start, sum.input_ports[1])
	type_setting(speed, "1.5")
	type_setting(start, "3")
	player.click(player.center(level.run_button))
	expect("a wrong head start is explained", level.message.text,
		"Case 1: the answer is 7, but your guess is 6. That is 1 too low.")
	type_setting(start, "4")
	reach(level.run_button)
	player.press(KEY_ENTER)
	await resize_game(Main.SMALLEST_WINDOW)
	board.type_dial(speed, "25")
	reach(speed.knob)
	await process_frame
	expect("the longest help fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("both dials together solve it", main.campaign.is_solved(1), true)
	expect("the last chapter opens after it", main.campaign.is_open(2), true)


func check_mouse() -> void:
	await open_board()
	var part := add_with_mouse(0)
	drag_wire(input_view(1), part.input_ports[0])
	drag_wire(input_view(2), part.input_ports[1])
	drag_wire(part, output_view(0).input_ports[0])
	expect("mouse wiring reaches the output at once", output_view(0).value_label.text, "10")

	drag_wire(input_view(0), part.input_ports[0])
	expect("a second wire replaces the first", output_view(0).value_label.text, "6")

	drag_wire(part, part.input_ports[0])
	expect("a loop is refused with a reason", board.status.text.contains("loop"), true)
	expect("a refused loop keeps the old wire", output_view(0).value_label.text, "6")

	var before := part.position
	var grip := player.center(part)
	player.drag(grip, grip + Vector2(70, 45))
	expect("dragging moves a part", part.position, before + Vector2(70, 45))
	player.drag(player.center(part), Vector2(5000, 5000))
	expect("a part stays on the board", board.surface.get_global_rect().encloses(part.get_global_rect()), true)
	part.place(before)

	player.click(player.center(input_view(1).output_port))
	player.click(player.center(output_view(1).input_ports[0]))
	expect("clicking two dots connects them", output_view(1).value_label.text, "5")
	drag_wire(input_view(0), null)
	expect("a wire dropped on nothing is discarded", board.picked, null)

	var wire: WireLayer.Wire = board.wire_layer.wires.filter(
		func(candidate: WireLayer.Wire) -> bool: return candidate.target == output_view(1).input_ports[0]
	)[0]
	var middle := wire.path.sample_baked(wire.path.get_baked_length() / 2)
	player.click(board.surface.get_global_transform() * middle)
	expect("clicking a wire removes it", output_view(1).value_label.text, "–")

	player.click(player.center(part.remove_button))
	expect("the remove button removes the part", board.parts.get_child_count(), 0)
	expect("removing a part removes its wires", output_view(0).value_label.text, "–")


func check_keyboard() -> void:
	await open_board()
	reach(board.part_buttons.get_child(1))
	player.press(KEY_ENTER)
	var part: PartView = board.parts.get_child(0)
	expect("a part added by keyboard is focused", root.gui_get_focus_owner(), part)

	var before := part.position
	player.press(KEY_RIGHT)
	player.press(KEY_DOWN)
	expect("arrow keys move a part", part.position, before + Vector2(24, 24))

	key_wire(input_view(0), part.input_ports[0])
	key_wire(input_view(1), part.input_ports[1])
	key_wire(part, output_view(1).input_ports[0])
	expect("keyboard wiring reaches the output", output_view(1).value_label.text, "8")

	key_wire(input_view(2), part.input_ports[1])
	expect("keyboard wiring replaces a wire", output_view(1).value_label.text, "5")
	expect("blame spreads to what it feeds", output_view(1).input_ports[0].is_blame, true)

	key_wire(part, part.input_ports[1])
	expect("a keyboard loop is refused with a reason", board.status.text.contains("loop"), true)

	reach(input_view(0).output_port)
	player.press(KEY_ENTER)
	player.press(KEY_ESCAPE)
	expect("Escape lets go of a wire", board.picked, null)

	reach(output_view(1).input_ports[0])
	player.press(KEY_DELETE)
	expect("Delete removes a wire", output_view(1).value_label.text, "–")

	reach(part)
	player.press(KEY_DELETE)
	expect("Delete removes a part", board.parts.get_child_count(), 0)


func check_solving() -> void:
	await open_board()
	player.click(player.center(level.run_button))
	expect("an unwired output is named", level.message.text.contains("“blame for a”"), true)

	var for_a := add_with_mouse(1)
	var for_b := add_with_mouse(0)
	drag_wire(input_view(1), for_a.input_ports[0])
	drag_wire(input_view(2), for_a.input_ports[1])
	drag_wire(for_a, output_view(0).input_ports[0])
	drag_wire(input_view(0), for_b.input_ports[0])
	drag_wire(input_view(2), for_b.input_ports[1])
	drag_wire(for_b, output_view(1).input_ports[0])
	expect("changing the wiring clears the last result", level.message.text, "")

	player.click(player.center(card(2)))
	expect("choosing a case puts it on the board", output_view(1).value_label.text, "4.5")
	player.click(player.center(level.run_button))
	expect("a wrong part names the case and both values", level.message.text.begins_with(
		"Case 1: raising a by 1 changes the error by 10, but your board says 7."), true)
	expect("the failing case is on the board", output_view(0).value_label.text, "7")
	expect("the failing case is marked in words", card(0).text.begins_with("Case 1: wrong"), true)
	expect("only the failing case is selected", card(0).button_pressed and not card(2).button_pressed, true)

	player.click(player.center(for_a.remove_button))
	reach(board.part_buttons.get_child(0))
	player.press(KEY_ENTER)
	var fixed: PartView = board.parts.get_child(1)
	key_wire(input_view(1), fixed.input_ports[0])
	key_wire(input_view(2), fixed.input_ports[1])
	key_wire(fixed, output_view(0).input_ports[0])
	reach(level.run_button)
	player.press(KEY_ENTER)
	expect("the correct wiring passes", level.message.text.begins_with("All 24 cases pass"), true)
	expect("passing is marked in words", card(3).text.begins_with("Case 4: passed"), true)


func check_unseen_case() -> void:
	var one_case := RegEx.create_from_string("(?m)^  \\{ a = (4|-1.5|0),.*\n")
	var text := one_case.sub(FileAccess.get_file_as_string(LEVEL), "", true)
	await open_only_level(text)
	expect("the shortened level shows one case", level.cases.get_child_count(), 1)
	var first := add_with_mouse(1)
	var lucky := add_with_mouse(1)
	var honest := add_with_mouse(0)
	drag_wire(input_view(0), first.input_ports[0])
	drag_wire(input_view(1), first.input_ports[1])
	drag_wire(first, lucky.input_ports[0])
	drag_wire(input_view(2), lucky.input_ports[1])
	drag_wire(lucky, output_view(0).input_ports[0])
	drag_wire(input_view(0), honest.input_ports[0])
	drag_wire(input_view(2), honest.input_ports[1])
	drag_wire(honest, output_view(1).input_ports[0])
	expect("the lucky wiring fits the visible case", output_view(0).value_label.text, "10")

	for attempt in 2:
		player.click(player.center(level.run_button))
		await process_frame
		expect("one failing generated case joins the row", level.cases.get_child_count(), 2)
	expect("the visible case still passes", card(0).text.begins_with("Case 1: passed"), true)
	expect("the generated case is marked wrong", card(1).text.contains(": wrong"), true)
	expect("the generated case is on the board", card(1).button_pressed, true)
	expect(
		"the message gives the board's value for the generated case",
		level.message.text.contains("your board says %s." % output_view(0).value_label.text),
		true
	)


func check_hints() -> void:
	await open_board()
	var openings: Array[String] = ["1. Imagine", "2. When a goes up", "3. With a = 3"]
	for count in openings.size():
		expect("hints wait to be asked for", level.hints.get_child_count(), count)
		reach(level.hint_button)
		player.press(KEY_ENTER)
		var hint: Label = level.hints.get_child(count)
		expect("hint %d comes next" % (count + 1), hint.text.begins_with(openings[count]), true)
	expect("there are only three hints", level.hint_button.disabled, true)


func check_broken_files() -> void:
	var broken := FileAccess.get_file_as_string(LEVEL).replace("fewest_parts = 2", "fewest_parts = two")
	await open_only_level(broken)
	expect("a malformed level is named", level.problem.text.begins_with("The level file 1-01.toml, line 13:"), true)
	expect("a malformed level hides the board", level.problem.visible and not board.is_visible_in_tree(), true)
	player.click(player.center(level.map_button))
	expect("a malformed level can be left", main.map.is_visible_in_tree(), true)


func check_progress() -> void:
	await open_two_levels()
	expect("the second level starts locked", main.map.cards[1].disabled, true)
	expect("a locked level says what to solve", main.map.cards[1].text.contains("solve 1.1 first"), true)
	player.click(player.center(main.map.cards[1]))
	expect("a locked level does not open", main.level, null)

	await choose_level(0)
	expect("there is no way on before solving", level.next_button.visible, false)
	solve_with_mouse()
	expect("solving names the new part", level.message.text.contains("Multiply × is now in your toolbox"), true)
	reach(level.next_button)
	player.press(KEY_ENTER)
	await enter_level()
	expect("the next level opens", level.title.text, "1.2 Second")
	expect("the unlocked part is offered", board.part_buttons.get_child_count(), 2)

	await resize_game(ROOMY_WINDOW)
	var part := add_with_mouse(1)
	drag_wire(input_view(0), part.input_ports[0])
	drag_wire(input_view(1), part.input_ports[1])
	drag_wire(part, output_view(0).input_ports[0])
	var grip := player.center(part)
	player.drag(grip, grip + Vector2(250, 90))
	expect("dragging a part saves its place", main.campaign.places(1)[0], part.position)
	reach(part)
	player.press(KEY_RIGHT)
	var place := part.position

	await restart()
	expect("a sound save needs no notice", main.map.notice.visible, false)
	expect("a solved level stays solved", main.map.cards[0].text.contains("Solved"), true)
	expect("the toolbox is on the map", main.map.toolbox.text, "Your toolbox: Multiply ×")
	await choose_level(1)
	expect("wiring survives a restart", output_view(0).value_label.text, "15")
	var restored: PartView = board.parts.get_child(0)
	await resize_game(Main.SMALLEST_WINDOW)
	expect("a smaller window moves the part", restored.position == place, false)
	expect("a smaller window keeps the part in view", board.surface.get_global_rect().encloses(
		restored.get_global_rect()), true)
	await resize_game(ROOMY_WINDOW)
	expect("parts return to where they were put", restored.position, place)


func check_resets() -> void:
	await open_two_levels()
	await choose_level(0)
	solve_with_mouse()
	await resize_game(Main.SMALLEST_WINDOW)
	reach(level.reset.ask_button)
	player.press(KEY_ENTER)
	await process_frame
	await process_frame
	expect("both answers fit in the smallest window", level.brief.get_global_rect().encloses(
		level.reset.choices.get_global_rect()), true)
	expect("resetting a level asks first", board.parts.get_child_count(), 2)
	expect("the safe answer is focused", root.gui_get_focus_owner(), level.reset.cancel_button)
	reach(level.reset.confirm_button)
	player.press(KEY_ENTER)
	await enter_level()
	expect("resetting a level clears its board", board.parts.get_child_count(), 0)
	expect("resetting a level locks the next", level.next_button.visible, false)

	solve_with_mouse()
	player.click(player.center(level.map_button))
	await process_frame
	var reset := main.map.reset
	reach(reset.ask_button)
	player.press(KEY_ENTER)
	player.press(KEY_ESCAPE)
	expect("Escape keeps all progress", main.campaign.is_solved(0), true)
	expect("Escape returns to the button", root.gui_get_focus_owner(), reset.ask_button)
	player.press(KEY_ENTER)
	expect("resetting everything asks first", main.campaign.is_solved(0), true)
	reach(reset.confirm_button)
	player.press(KEY_ENTER)
	expect("the map shows the reset", main.map.cards[1].disabled, true)
	await restart()
	expect("a full reset survives a restart", main.map.cards[1].disabled, true)


func check_failed_save() -> void:
	await open_two_levels()
	await choose_level(0)
	var obstacle := main.save_path.get_basename() + ".unfinished"
	DirAccess.make_dir_absolute(obstacle)
	solve_with_mouse()
	expect("a failed save is reported in the level", board.status.text.contains("could not be saved"), true)
	level.reset.confirmed.emit()
	expect("a reset that can't be saved keeps the board", board.parts.get_child_count(), 2)
	player.click(player.center(level.map_button))
	await process_frame
	expect("a failed save is reported on the map", main.map.notice.text.contains("could not be saved"), true)
	DirAccess.remove_absolute(obstacle)
	await choose_level(0)
	add_with_mouse(0)
	expect("the report goes once saving works", board.status.text, "")


func check_damaged_save() -> void:
	await open_two_levels()
	await choose_level(0)
	solve_with_mouse()
	var file := FileAccess.open(main.save_path, FileAccess.WRITE)
	file.store_string("version = ")
	file.close()
	await restart()
	expect("a damaged save is reported", main.map.notice.is_visible_in_tree(), true)
	var kept := main.save_path.get_basename() + ".damaged-1.toml"
	expect("the notice says where the save went", main.map.notice.text.contains(kept), true)
	expect("the damaged save is kept", FileAccess.get_file_as_string(kept), "version = ")


func open_first_levels() -> void:
	await start_game("res://levels", new_save_path())
	await choose_level(0)


func open_board() -> void:
	await open_only_level(FileAccess.get_file_as_string(LEVEL))


func open_only_level(text: String) -> void:
	await start_game(write_levels({"1-01.toml": text}), new_save_path())
	await choose_level(0)


func open_two_levels() -> void:
	var text := FileAccess.get_file_as_string(LEVEL)
	var first := text.replace("unlocks = []", 'unlocks = ["multiply"]')
	var second := text.replace('"multiply", "add"', '"add"').replace("Blame the inputs", "Second")
	await start_game(write_levels({"1-01.toml": first, "1-02.toml": second}), new_save_path())


func write_levels(texts: Dictionary[String, String]) -> String:
	var folder := scratch.get_current_dir().path_join("levels-%d" % games_started)
	DirAccess.make_dir_absolute(folder)
	for file_name in texts:
		var file := FileAccess.open(folder.path_join(file_name), FileAccess.WRITE)
		file.store_string(texts[file_name])
		file.close()
	return folder


func new_save_path() -> String:
	return scratch.get_current_dir().path_join("save-%d/progress.toml" % games_started)


func restart() -> void:
	await start_game(main.levels_folder, main.save_path)


func start_game(levels_folder: String, save_path: String) -> void:
	if main:
		main.queue_free()
		await process_frame
	games_started += 1
	main = load("res://main.tscn").instantiate()
	main.levels_folder = levels_folder
	main.save_path = save_path
	root.add_child(main)
	main.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	await process_frame
	await process_frame


func resize_game(extent: Vector2) -> void:
	main.size = extent
	await process_frame
	await process_frame


func choose_level(index: int) -> void:
	player.click(player.center(main.map.cards[index]))
	await enter_level()


func enter_level() -> void:
	await process_frame
	await process_frame
	level = main.level
	board = level.board_view


func solve_with_mouse() -> void:
	for output in 2:
		var part := add_with_mouse(0)
		drag_wire(input_view(1 - output), part.input_ports[0])
		drag_wire(input_view(2), part.input_ports[1])
		drag_wire(part, output_view(output).input_ports[0])
	player.click(player.center(level.run_button))
	expect("the level is solved", main.campaign.is_solved(level.index), true)


func card(index: int) -> CaseCard:
	return level.cases.get_child(index)


func guesses() -> Array:
	return level.cases.get_children().map(
		func(shown: CaseCard) -> String: return shown.text.get_slice("guess ", 1)
	)


func type_setting(dial: DialView, text: String) -> void:
	reach(dial.field)
	player.type(text)
	player.press(KEY_ENTER)


func add_with_mouse(button_index: int) -> PartView:
	var count := board.parts.get_child_count()
	player.click(player.center(board.part_buttons.get_child(button_index)))
	expect("clicking a part button adds a part", board.parts.get_child_count(), count + 1)
	return board.parts.get_child(count)


func input_view(index: int) -> NodeView:
	return board.inputs.get_child(index)


func output_view(index: int) -> NodeView:
	return board.outputs.get_child(index)


func drag_wire(source: NodeView, target: Port) -> void:
	var end := player.center(target) if target else player.center(board.surface) + Vector2(0, 200)
	player.drag(player.center(source.output_port), end)


func key_wire(source: NodeView, target: Port) -> void:
	reach(source.output_port)
	player.press(KEY_ENTER)
	reach(target)
	player.press(KEY_ENTER)


func reach(control: Control) -> void:
	expect("Tab reaches %s" % control.accessibility_name, player.tab_to(control), true)


func expect(what: String, actual: Variant, expected: Variant) -> void:
	if actual != expected:
		failures += 1
		printerr("Game check failed: %s. Expected %s, got %s." % [what, expected, actual])
