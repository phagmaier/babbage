extends SceneTree

const LEVEL := "res://levels/2-04.toml"

var player: CheckPlayer
var main: Node
var level: LevelView
var board: BoardView
var failures := 0
var errors := ErrorCounter.new()


func _initialize() -> void:
	if not ClassDB.class_exists(&"Board"):
		printerr("Game check failed: the Rust library did not load, so Board is missing")
		quit(1)
		return
	OS.add_logger(errors)
	player = CheckPlayer.new(root)
	await check_mouse()
	await check_keyboard()
	await check_solving()
	await check_unseen_case()
	await check_hints()
	await check_broken_files()
	expect("nothing reports an error while playing", errors.count, 0)
	if failures == 0:
		print("Game check passed")
	quit(mini(failures, 1))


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
	await open_level("one-case.toml", text)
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
	await open_level("broken.toml", broken)
	expect("a malformed level is named", level.problem.text.begins_with("The level file broken.toml, line 13:"), true)
	expect("a malformed level hides the board", level.problem.visible and not board.is_visible_in_tree(), true)
	await open_bare_level()
	level.open("res://levels/missing.toml")
	expect("a missing level is named", level.problem.text.contains("missing.toml"), true)


func open_board() -> void:
	var opened: Node = load("res://main.tscn").instantiate()
	await enter(opened, opened.get_node("Level"))


func open_level(file_name: String, text: String) -> void:
	await open_bare_level()
	level.read(file_name, text)
	await process_frame


func open_bare_level() -> void:
	var opened := MarginContainer.new()
	opened.theme = GameTheme.build()
	var bare: LevelView = load("res://level/level.tscn").instantiate()
	opened.add_child(bare)
	await enter(opened, bare)


func enter(opened: Control, opened_level: LevelView) -> void:
	if main:
		main.queue_free()
		await process_frame
	main = opened
	level = opened_level
	root.add_child(main)
	main.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	await process_frame
	await process_frame
	board = level.board_view


func card(index: int) -> CaseCard:
	return level.cases.get_child(index)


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
