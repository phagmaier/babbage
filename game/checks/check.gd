extends SceneTree

var player: CheckPlayer
var board: BoardView
var failures := 0


func _initialize() -> void:
	if not ClassDB.class_exists(&"Board"):
		printerr("Game check failed: the Rust library did not load, so Board is missing")
		quit(1)
		return
	player = CheckPlayer.new(root)
	await check_mouse()
	await check_keyboard()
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


func open_board() -> void:
	if board:
		board.owner.queue_free()
		await process_frame
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	board = main.get_node("Board")
	await process_frame
	await process_frame


func add_with_mouse(button_index: int) -> PartView:
	player.click(player.center(board.part_buttons.get_child(button_index)))
	expect("clicking a part button adds a part", board.parts.get_child_count(), 1)
	return board.parts.get_child(0)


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
