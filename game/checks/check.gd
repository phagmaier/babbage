extends SceneTree

const LEVEL := "res://levels/2-04.toml"
const ROOMY_WINDOW := Vector2(1280, 720)
const LAPTOP_WINDOW := Vector2(1366, 700)
const DESKTOP_WINDOW := Vector2(1920, 1010)
const VISIBLE_AND_GENERATED_CASES := 23
const CASE_WITH_LONG_LISTS := 15
const ROADS_LEFT := 200.0
const GAP_BETWEEN_FONTS := 2.0
const GROUPS := "res://checks/groups.json"
const LOOP := 1
const TRAINING := 2
const LOOP_BEFORE_BEND := 0
const BEND := 1
const LETTER_MODEL := 1
const NAME_MODEL := 1
const HELD_OUT := 2
const Q := 17
const U := 21
const X := 24
const RIGHT_PICKER: Array[String] = [
	"def pick(chances, roll):",
	"    total = 0",
	"    for letter in range(27):",
	"        total += chances[letter]",
	"        if roll < total:",
	"            return letter",
]
const PICKER_FROM_COUNTS: Array[String] = [
	"def pick(counts, roll):",
	"    total = 0",
	"    for letter in range(len(counts)):",
	"        total = total + counts[letter]",
	"        if roll * sum(counts) < total:",
	"            return letter",
]
const RIGHT_LOOP: Array[String] = [
	"def make_name():",
	"    last = [0, 0, 0]",
	"    name = []",
	"    while True:",
	"        letter = pick(guess(last), roll())",
	"        if letter == 0:",
	"            return name",
	"        name.append(letter)",
	"        last = [last[1], last[2], letter]",
]
const PICKING := 1
const MODEL_THAT_SPEAKS := 2
const SPEAKING := 3
const LONGEST_FRAME_IN_MILLISECONDS := 250
const LONGEST_DRAG_IN_MILLISECONDS := 5000
const MOST_WHEEL_TURNS := 60
const SECONDS_FOR_SOUNDS_TO_STOP := 0.5
const CLICK := AccessibilityServer.ACTION_CLICK
const FOCUS := AccessibilityServer.ACTION_FOCUS
const SET_VALUE := AccessibilityServer.ACTION_SET_VALUE
const PICTURE_FOLDER := "BABBAGE_PICTURES"
const WIDESCREEN_LAPTOP := Vector2(1366, 768)
const EVERY_PART := (
	'parts = ["log", "context_input", "hidden_layer", "score_layer", "letter_layer", "letter_input",'
	+ ' "divide", "count_table", "surprise", "entropy_meter", "softmax", "letter_error", "subtract",'
	+ ' "letter_error_backward", %s]'
)
const WIDE_MACHINES := {
	"2-06": {
		"parts": ["Error, backward", "Add, backward", "Total, backward", "Multiply, backward"],
		"wires": [
			[2, 0, 0, 0], [3, 0, 0, 1], [4, 0, 1, 0], [5, 0, 2, 0], [0, 0, 3, 0], [1, 0, 3, 1],
			[6, 0, 3, 2], [7, 1, 4, 0], [5, 1, 5, 0],
		],
	},
	"2-10": {
		"parts": ["Layer", "Bend", "Neuron"],
		"wires": [[0, 0, 0, 0], [1, 0, 1, 0], [2, 0, 2, 0], [3, 0, 3, 0]],
	},
	"3-08": {
		"parts": ["Softmax", "Letter input", "Subtract −"],
		"wires": [[0, 0, 0, 0], [1, 0, 1, 0], [2, 0, 2, 0], [3, 0, 2, 1], [4, 0, 3, 0]],
	},
	"3-09": {
		"parts": ["Letter input", "Letter layer", "Softmax"],
		"wires": [[0, 0, 0, 0], [1, 0, 1, 0], [2, 0, 2, 0], [3, 0, 3, 0]],
	},
	"3-10": {
		"parts": ["Context input", "Hidden layer", "Bend", "Score layer", "Softmax"],
		"wires": [[0, 0, 0, 0], [1, 0, 1, 0], [2, 0, 2, 0], [3, 0, 3, 0], [4, 0, 4, 0], [5, 0, 5, 0]],
	},
	"skip-3-04-and-3-05": {
		"parts": ["Log", "Dot", "Dial", "Multiply ×"],
		"wires": [
			[0, 0, 0, 0], [0, 0, 1, 0], [1, 0, 1, 1], [2, 0, 3, 0], [3, 0, 3, 1], [4, 0, 4, 0],
		],
	},
}
const WIDE_LEVEL := 1
const PARTS_BEFORE_CHAPTER_3 := (
	'"dial", "multiply", "add", "error", "average_error", "several_dials", "total", "dot", "neuron",'
	+ ' "nudge", "step", "add_backward", "multiply_backward", "error_backward", "total_backward",'
	+ ' "neuron_backward", "split_backward", "layer", "bend"'
)

var player: CheckPlayer
var main: Main
var level: LevelView
var board: BoardView
var failures := 0
var errors := ErrorCounter.new()
var scratch := DirAccess.create_temp("babbage-check-%d" % OS.get_process_id())
var games_started := 0


func _initialize() -> void:
	if not ClassDB.class_exists(&"Board"):
		printerr("Game check failed: the Rust library did not load, so Board is missing")
		quit(1)
		return
	OS.add_logger(errors)
	player = CheckPlayer.new(root)
	await process_frame
	var groups: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(GROUPS))
	expect("every scenario is in one group", scenarios_in(groups), scenarios_here())
	var chosen := OS.get_cmdline_user_args()
	for group: String in chosen if chosen else PackedStringArray(groups.keys()):
		expect("there is a group called %s" % group, groups.has(group), true)
		for scenario: String in groups.get(group, []):
			await call(scenario)
	expect("nothing reports an error while playing", errors.count, 0)
	if main:
		main.queue_free()
		await create_timer(SECONDS_FOR_SOUNDS_TO_STOP).timeout
	if failures == 0:
		print("Game check passed: %s" % (", ".join(chosen) if chosen else "all groups"))
	quit(mini(failures, 1))


func scenarios_in(groups: Dictionary) -> Array:
	var names := []
	for group: Array in groups.values():
		names.append_array(group)
	names.sort()
	return names


func scenarios_here() -> Array:
	var script: Script = get_script()
	var names := script.get_script_method_list().map(
		func(method: Dictionary) -> String: return method.name
	).filter(func(method: String) -> bool: return method.begins_with("check_"))
	names.sort()
	return names


func check_turning_dials() -> void:
	await open_first_levels()
	expect("the first level opens first", level.title.text, "1.1 One dial")
	expect("answers are visible before wiring", card(3).text.ends_with("answer 25\nguess –"), true)
	var dial: DialView = add_with_mouse(0)
	var product := add_with_mouse(1)
	await drag_wire(input_view(0), product.input_ports[0])
	await drag_wire(dial, product.input_ports[1])
	await drag_wire(product, output_view(0).input_ports[0])
	expect("a new dial starts at zero", guesses(), ["0", "0", "0", "0"])

	var place := dial.position
	var grip := player.center(dial.dials[0].knob)
	player.move_mouse(grip)
	player.set_button(grip, true)
	player.move_mouse(grip + Vector2(0, -80), true)
	expect("every guess follows the dial while it turns", guesses(), ["4", "8", "14", "20"])
	expect("the turned value travels the wires", output_view(0).value_labels[0].text, "4")
	expect("a half-turned dial is not saved yet", main.campaign.board(0).setting_of(dial.node_id, 0), 0.0)
	player.set_button(grip + Vector2(0, -80), false)
	expect("letting go saves the dial", main.campaign.board(0).setting_of(dial.node_id, 0), 2.0)
	expect("turning a dial does not move its part", dial.position, place)

	player.click(player.center(level.run_button))
	expect("a wrong setting names the case and the distance", level.message.text,
		"Case 1: the answer is 5, but your guess is 4. That is 1 too low.")
	reach(dial.dials[0].knob)
	player.press(KEY_PAGEUP)
	expect("Page Up turns by one", dial.dials[0].field.text, "3")
	expect("turning a dial clears the last result", level.message.text, "")
	player.press(KEY_DOWN)
	player.press(KEY_LEFT)
	player.press(KEY_UP, true)
	expect("arrow keys turn in small steps", dial.dials[0].field.text, "2.81")
	expect("arrow keys leave the part in place", dial.position, place)
	expect("arrow keys save the dial", main.campaign.board(0).setting_of(dial.node_id, 0), 2.81)
	player.drag(grip, grip + Vector2(0, -2000))
	expect("a dial stops at its limit", dial.dials[0].field.text, "10")


func check_typing_dials() -> void:
	await open_first_levels()
	var dial: DialView = add_with_mouse(0)
	var product := add_with_mouse(1)
	await drag_wire(input_view(0), product.input_ports[0])
	await drag_wire(dial, product.input_ports[1])
	await drag_wire(product, output_view(0).input_ports[0])

	reach(dial.dials[0].field)
	player.type("-2.5")
	player.press(KEY_ENTER)
	expect("a typed number turns the dial", guesses(), ["−5", "−10", "−17.5", "−25"])
	player.type("25")
	player.press(KEY_ENTER)
	expect("a number out of reach is refused with a reason", board.status.text,
		"A dial only goes from −10 to 10.")
	expect("a refused number changes nothing", dial.dials[0].field.text, "−2.5")
	player.type("x")
	player.press(KEY_ESCAPE)
	expect("Escape restores the number", dial.dials[0].field.text, "−2.5")
	player.press(KEY_BACKSPACE)
	player.press(KEY_ESCAPE)
	player.press(KEY_ESCAPE)
	player.press(KEY_BACKSPACE)
	expect("Backspace in the number keeps the part", board.parts.get_child_count(), 2)

	player.click(player.center(dial.dials[0].field))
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
	var titles := titles_offered()
	expect("the second level offers the unlocked parts", titles, ["Add +", "Dial", "Multiply ×"])
	var speed: DialView = add_with_mouse(1)
	var product := add_with_mouse(2)
	var sum := add_with_mouse(0)
	await drag_wire(input_view(0), product.input_ports[0])
	await drag_wire(speed, product.input_ports[1])
	await drag_wire(product, sum.input_ports[0])
	await drag_wire(sum, output_view(0).input_ports[0])
	player.press(KEY_TAB)
	reach(board.toolbox.row_buttons[1])
	player.press(KEY_ENTER)
	var start: DialView = board.parts.get_child(3)
	key_wire(start, sum.input_ports[1])
	type_setting(speed, "1.5")
	type_setting(start, "3")
	player.click(player.center(level.run_button))
	expect("a wrong head start is explained", level.message.text,
		"Case 1: the answer is 7, but your guess is 6. That is 1 too low.")
	await picture("head-start-wrong")
	type_setting(start, "4")
	reach(level.run_button)
	player.press(KEY_ENTER)
	await resize_game(Main.SMALLEST_WINDOW)
	board.type_dial(speed, 0, "25")
	reach(speed.dials[0].knob)
	await process_frame
	expect("the longest help fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("both dials together solve it", main.campaign.is_solved(1), true)
	expect("the third level opens after it", main.campaign.is_open(2), true)


func check_building_error() -> void:
	await start_game(write_levels(levels_from_error()), new_save_path())
	await choose_level(0)
	expect("each case shows the error it needs", card(0).text.ends_with("needed 9\nerror –"), true)
	var minus: DialView = add_with_mouse(0)
	var opposite := add_with_mouse(1)
	var gap := add_with_mouse(2)
	await drag_wire(input_view(1), opposite.input_ports[0])
	await drag_wire(minus, opposite.input_ports[1])
	await drag_wire(input_view(0), gap.input_ports[0])
	await drag_wire(opposite, gap.input_ports[1])
	await drag_wire(gap, output_view(0).input_ports[0])
	type_setting(minus, "-1")
	player.click(player.center(level.run_button))
	expect("misses that cancel are shown cancelling", level.message.text,
		"Case 1: the error should be 9, but yours is 3. A guess 3 too high gives 3 and one 3 too low"
		+ " gives −3. Added up they cancel out to 0, as if both guesses were right.")
	expect("the cancelling case is on the board", output_view(0).value_labels[0].text, "3")
	var square := add_with_mouse(1)
	await drag_wire(gap, square.input_ports[0])
	await drag_wire(gap, square.input_ports[1])
	await drag_wire(square, output_view(0).input_ports[0])
	expect("new parts are placed side by side", overlapping_parts(), 0)
	player.click(player.center(level.run_button))
	expect("the player's Error joins the toolbox", level.message.text.contains(
		"Error is now in your toolbox"), true)


func check_reusing_error() -> void:
	player.click(player.center(level.next_button))
	await enter_level()
	expect("the pile opens next", level.title.text, "1.2 The whole pile")
	expect("the player's Error is offered", board.toolbox.row_buttons[3].text, "Error")
	var errors_used: Array[BuiltView] = [add_with_mouse(3), add_with_mouse(3)]
	for index in 4:
		@warning_ignore("integer_division")
		await drag_wire(input_view(index), errors_used[index / 2].input_ports[index % 2])
	expect("the reused part works", errors_used[1].value_labels[0].text, "9")

	await drag_wire(input_view(3), errors_used[0].input_ports[0])
	await drag_wire(input_view(0), errors_used[0].input_ports[1])
	player.click(player.center(errors_used[0].open_button))
	await process_frame
	await process_frame
	var opened := level.opened_board
	expect("opening a part shows where its wiring is from", level.inside_caption.text,
		"Your wiring from 1.1, with the numbers reaching this part now.")
	expect("opening a part shows the player's own parts", opened.parts.get_child_count(), 4)
	expect("opening a part shows its wires", opened.wire_layer.wires.size(), 7)
	var titles := opened.inputs.get_children().map(func(view: NodeView) -> String: return view.value_labels[0].text)
	expect("the numbers inside are the ones arriving", titles, ["4", "7"])
	expect("the opened wiring gives the same result", opened.outputs.get_child(0).value_labels[0].text, "9")
	expect("the board is out of the way", board.is_visible_in_tree(), false)
	await picture("error-opened")
	var shown: PartView = opened.parts.get_child(1)
	var place := shown.position
	player.drag(player.center(shown), player.center(shown) + Vector2(60, 60))
	player.click(player.center(shown.input_ports[0]))
	expect("the opened wiring can't be moved", shown.position, place)
	expect("the opened wiring can't be rewired", opened.wire_layer.wires.size(), 7)
	expect("the opened wiring has no buttons", shown.remove_button.visible, false)
	player.press(KEY_TAB)
	expect("Tab stays out of the opened wiring", opened.is_ancestor_of(root.gui_get_focus_owner()), false)
	player.press(KEY_ESCAPE)
	expect("Escape returns to the board", board.is_visible_in_tree(), true)
	expect("closing returns to the part", root.gui_get_focus_owner(), errors_used[0].open_button)
	player.press(KEY_ENTER)
	expect("a part opens by keyboard", level.inside.visible, true)
	expect("the way back is focused", root.gui_get_focus_owner(), level.close_button)
	player.press(KEY_ENTER)
	expect("the way back works by keyboard", board.is_visible_in_tree(), true)

	await drag_wire(input_view(0), errors_used[0].input_ports[0])
	await drag_wire(input_view(1), errors_used[0].input_ports[1])
	var total := add_with_mouse(2)
	var half: DialView = add_with_mouse(0)
	var average := add_with_mouse(1)
	for slot in 2:
		await drag_wire(errors_used[slot], total.input_ports[slot])
	await drag_wire(total, average.input_ports[0])
	await drag_wire(half, average.input_ports[1])
	await drag_wire(average, output_view(0).input_ports[0])
	type_setting(half, "0.5")
	player.click(player.center(level.run_button))
	expect("reused parts solve the pile", main.campaign.is_solved(1), true)
	player.click(player.center(errors_used[0].open_button))
	var obstacle := main.save_path.get_basename() + ".unfinished"
	DirAccess.make_dir_absolute(obstacle)
	level.reset.confirmed.emit()
	expect("a failed reset is reported where it can be seen", board.status.is_visible_in_tree()
		and board.status.text.contains("could not be saved"), true)
	DirAccess.remove_absolute(obstacle)
	main.campaign.reset_level(0)
	player.click(player.center(errors_used[0].open_button))
	expect("a part without a solution says what to solve", board.status.text,
		"Solve 1.1 again to see your wiring inside this part.")


func check_several_dials() -> void:
	player.click(player.center(level.next_button))
	await enter_level()
	expect("more clues open next", level.title.text, "1.3 More clues")
	var results: Array[PartView] = []
	for clue in 3:
		var dial: DialView = add_with_mouse(0)
		var product := add_with_mouse(1)
		await drag_wire(input_view(clue), product.input_ports[0])
		await drag_wire(dial, product.input_ports[1])
		type_setting(dial, ["1.5", "0.7", "-0.4"][clue])
		results.append(product)
	for index in 2:
		var sum := add_with_mouse(2)
		await drag_wire(results[index] if index == 0 else results[-1], sum.input_ports[0])
		await drag_wire(results[index + 1], sum.input_ports[1])
		results.append(sum)
	await drag_wire(results[-1], output_view(0).input_ports[0])
	expect("eight parts fit side by side", overlapping_parts(), 0)
	await picture("several-dials-wired")
	player.click(player.center(level.run_button))
	expect("three clues with three dials solve it", main.campaign.is_solved(2), true)

	player.click(player.center(level.next_button))
	await enter_level()
	var titles := titles_offered()
	expect("the built parts are offered", titles.slice(-2), ["Average error", "Several dials"])
	var part: BuiltView = add_with_mouse(titles.size() - 1)
	for clue in 3:
		await drag_wire(input_view(clue), part.input_ports[clue])
	await drag_wire(part, output_view(0).input_ports[0])
	type_dials(part, ["1.5", "0.7", "-0.4"])
	expect("each dial works on its own clue", guesses(), ["6", "13", "2", "9.8"])
	var grip := player.center(part.dials[1].knob)
	player.drag(grip, grip + Vector2(0, -8))
	expect("a knob inside the part turns its own dial", part.dials[1].field.text, "0.9")
	expect("letting go saves that dial", main.campaign.board(3).setting_of(part.node_id, 1), 0.9)
	player.click(player.center(part.open_button))
	expect("a part with dials opens with the dials as solved", level.inside_caption.text,
		"Your wiring from 1.3, with its case 1 and the dials you set there.")
	expect("its case 1 is inside", level.opened_board.outputs.get_child(0).value_labels[0].text, "6")
	player.click(player.center(level.close_button))
	add_with_mouse(titles.size() - 2)
	await resize_game(Main.SMALLEST_WINDOW)
	expect("every part button fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))


func check_bundles() -> void:
	await start_game(write_levels(levels_with_bundles()), new_save_path())
	await choose_level(0)
	await resize_game(ROOMY_WINDOW)
	expect("both results are compared", card(0).text.ends_with("dot –, needed 11\nneuron –, needed 13"), true)
	expect("a list is shown in brackets", input_view(0).value_labels[0].text, "[4, 10, 5]")
	var product := add_with_mouse(0)
	var total := add_with_mouse(2)
	var sum := add_with_mouse(1)
	await drag_wire(input_view(0), product.input_ports[0])
	await drag_wire(input_view(2), product.input_ports[1])
	expect("a list and a number are refused with both lengths", board.status.text,
		"Multiply × needs two inputs of the same length, but it would get a list of 3 and a single number.")
	expect("a refused wire is not added", list_lengths(), [3])
	await drag_wire(input_view(1), product.input_ports[1])
	expect("the result of two lists is a list", product.value_labels[0].text, "[6, 7, −2]")
	await drag_wire(product, output_view(0).input_ports[0])
	expect("an output refuses a list", board.status.text,
		"This output takes a single number, but it would get a list of 3.")
	key_wire(product, total.input_ports[0])
	await drag_wire(total, output_view(0).input_ports[0])
	await drag_wire(total, sum.input_ports[0])
	await drag_wire(input_view(2), sum.input_ports[1])
	await drag_wire(sum, output_view(1).input_ports[0])
	var lengths := list_lengths()
	lengths.sort()
	expect("only wires with lists show a length", lengths, [0, 0, 0, 0, 3, 3, 3])
	player.click(player.center(level.run_button))
	expect("bundled wiring solves both parts", main.campaign.is_solved(0), true)

	expect("a list's length covers no dot", covered_dots(), [])
	await picture("bundles-solved")
	player.click(player.center(level.next_button))
	await enter_level()
	var dot: BuiltView = add_with_mouse(3)
	var neuron: BuiltView = add_with_mouse(4)
	expect("Dot and Neuron fit side by side", overlapping_parts(), 0)
	await drag_wire(input_view(0), dot.input_ports[0])
	await drag_wire(input_view(1), dot.input_ports[1])
	await drag_wire(dot, output_view(0).input_ports[0])
	await drag_wire(input_view(0), neuron.input_ports[0])
	await drag_wire(neuron, output_view(1).input_ports[0])
	type_dials(neuron, ["1.5", "0.7", "-0.4", "2"])
	expect("the player's Dot and Neuron match the wiring", card(0).text.ends_with(
		"dot 11, needed 11\nneuron 13, needed 13"), true)
	player.click(player.center(neuron.open_button))
	var opened := level.opened_board
	var arriving := opened.inputs.get_children().map(func(view: NodeView) -> String: return view.value_labels[0].text)
	expect("a Neuron opens with its own dials", arriving, ["[4, 10, 5]", "[1.5, 0.7, −0.4]", "2"])
	expect("the opened Neuron gives the same result", opened.outputs.get_child(1).value_labels[0].text, "13")
	var inside := [numbers_inside(opened), opened.parts.get_child_count()]
	expect("a screen reader can ask for something inside", use_everything_inside(opened) > 0, true)
	expect("a screen reader changes nothing inside", [numbers_inside(opened), opened.parts.get_child_count()], inside)
	ScreenReader.use(level.close_button, CLICK)
	expect("a screen reader can close the part", level.opened_board, null)
	ScreenReader.use(neuron.open_button, CLICK)
	expect("a screen reader can open it again", level.opened_board != null, true)
	player.click(player.center(level.close_button))
	await resize_game(Main.SMALLEST_WINDOW)
	expect("list cases fit the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))


func check_skip_challenge() -> void:
	await start_game(write_levels(levels_with_challenge()), new_save_path())
	expect("a skip challenge says what it skips", main.map.cards[0].text,
		"Skip challenge: Vectors\nOptional: skips 1.5 and 1.6")
	expect("the later levels start locked", main.map.cards.map(
		func(shown: LevelCard) -> bool: return shown.disabled
	), [false, false, true, true])
	await choose_level(0)
	player.click(player.center(level.run_button))
	expect("a failed challenge leads nowhere", level.next_button.visible, false)
	var product := add_with_mouse(0)
	var total := add_with_mouse(2)
	var sum := add_with_mouse(1)
	await drag_wire(input_view(0), product.input_ports[0])
	await drag_wire(input_view(1), product.input_ports[1])
	await drag_wire(product, total.input_ports[0])
	await drag_wire(total, sum.input_ports[0])
	await drag_wire(input_view(2), sum.input_ports[1])
	await drag_wire(sum, output_view(0).input_ports[0])
	player.click(player.center(level.run_button))
	expect("passing the challenge names the parts", level.message.text.contains(
		"Neuron is now in your toolbox"), true)
	await resize_game(Main.SMALLEST_WINDOW)
	expect("a passed challenge fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	player.click(player.center(level.map_button))
	await process_frame
	await process_frame
	expect("skipped levels are marked and playable", main.map.cards.map(
		func(shown: LevelCard) -> String: return shown.text.get_slice("\n", 1)
	), ["Passed", "Skipped, ready to play", "Skipped, ready to play", "Play next"])
	await choose_level(0)
	await scroll_page_to(level.next_button)
	player.click(player.center(level.next_button))
	await enter_level()
	expect("the challenge leads past the skipped levels", level.title.text, "1.7 Tune it by hand")
	var titles := titles_offered()
	var neuron: BuiltView = add_with_mouse(titles.find("Neuron"))
	player.click(player.center(neuron.open_button))
	expect("a skipped part says where its wiring comes from", board.status.text,
		"You skipped 1.6. Solve it to see your own wiring inside this part.")


func check_tuning() -> void:
	var text := FileAccess.get_file_as_string("res://levels/1-07.toml")
	var supplied := text.replace("parts = []", 'parts = ["neuron"]')
	await start_game(
		write_levels({"1-01.toml": supplied, "2-01.toml": FileAccess.get_file_as_string(LEVEL)}),
		new_save_path()
	)
	await choose_level(0)
	expect("there is no error before wiring", level.average_error.text, "Average error –")
	player.click(player.center(level.run_button))
	expect("an unwired machine is named", level.message.text, "Nothing is reaching “guess” yet.")
	var neuron: BuiltView = add_with_mouse(0)
	await drag_wire(input_view(0), neuron.input_ports[0])
	await drag_wire(neuron, output_view(0).input_ports[0])
	var error_at_rest := level.average_error.text
	expect("wiring shows an error", error_at_rest == "Average error –", false)
	player.click(player.center(level.run_button))
	expect("only the biggest miss is marked", level.cases.get_children().map(
		func(shown: CaseCard) -> String: return shown.text.get_slice("\n", 0)
	), ["Case 1", "Case 2", "Case 3", "Case 4: biggest miss"])
	expect("the biggest miss is on the board", card(3).button_pressed, true)

	var best_at_rest := main.campaign.best_error_text(0)
	var grip := player.center(neuron.dials[0].knob)
	player.move_mouse(grip)
	player.set_button(grip, true)
	sounds_heard()
	player.move_mouse(grip + Vector2(0, -40), true)
	expect("turning a dial is silent", sounds_heard(), [])
	expect("the error follows a dial while it turns", level.average_error.text == error_at_rest, false)
	expect("a half-turned dial sets no best", main.campaign.best_error_text(0), best_at_rest)
	player.set_button(grip + Vector2(0, -40), false)
	expect("letting go sets a new best", level.error_goal.text,
		"Get it below 1. Your best so far: %s" % main.campaign.best_error_text(0))
	expect("the new best is better", main.campaign.best_error_text(0) == best_at_rest, false)
	type_dials(neuron, ["1.7", "-0.3", "-0.6", "6.2"])
	expect("tuned dials bring the error down", level.average_error.text, "Average error 0.28")
	player.click(player.center(level.run_button))
	expect("an error below the limit solves it", main.campaign.is_solved(0), true)
	await picture("tuning-solved")
	type_dials(neuron, ["0"])
	expect("a worse setting keeps the best", main.campaign.best_error_text(0), "0.28")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("tuning fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	neuron.place(board.free_place(neuron))
	expect("a whole Neuron fits on the smallest board", board.surface.get_global_rect().encloses(
		neuron.get_global_rect()), true)
	for end: NodeView in [input_view(0), output_view(0)]:
		expect("a Neuron fits between the ends", end.get_rect().intersects(neuron.get_rect()), false)
	reach(neuron.dials[3].field)
	await process_frame
	await process_frame
	for shown: Control in [neuron.dials[0].knob, neuron.dials[3].knob, level.average_error]:
		expect("the dials and the error are in view together", level.work.get_global_rect().encloses(
			shown.get_global_rect()), true)


func check_ending() -> void:
	expect("the last level leads to the end of the chapter", level.next_button.text, "End of chapter")
	reach(level.next_button)
	player.press(KEY_ENTER)
	await process_frame
	await process_frame
	var ending := main.ending
	expect("the ending fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("the ending names the chapter", ending.heading.text, "End of chapter 1")
	expect("the ending shows the best error", ending.best_error.text, "Your best average error: 0.28")
	expect("Babbage shows the solved dials", ending.figure.settings,
		PackedFloat64Array([1.7, -0.3, -0.6, 6.2]))
	expect("the way on is focused", root.gui_get_focus_owner(), ending.next_button)
	await picture("ending")
	player.click(player.center(ending.map_button))
	await process_frame
	expect("the ending can be left for the map", main.map.is_visible_in_tree(), true)
	expect("the ending is gone", main.ending, null)
	expect("Babbage has the solved dials on the map", [main.map.portrait.figure.settings,
		main.map.portrait.figure.wakefulness, main.map.portrait.figure.has_voice],
		[PackedFloat64Array([1.7, -0.3, -0.6, 6.2]), 1.0, false])

	await restart()
	await choose_level(0)
	expect("the best error survives a restart", level.error_goal.text.ends_with("best so far: 0.28"), true)
	player.click(player.center(level.next_button))
	await process_frame
	await process_frame
	player.press(KEY_ENTER)
	await enter_level()
	expect("the ending leads to the next chapter", level.title.text, "2.1 Blame the inputs")


func check_slope() -> void:
	await start_game(write_levels(levels_with_curves()), new_save_path())
	await choose_level(0)
	var curve := level.curve
	expect("the curve shows every setting", [curve.plot.curve[0].x, curve.plot.curve[-1].x], [-10.0, 10.0])
	expect("the marker starts at case 1", curve.plot.marker, Vector2(2, 7.5))
	expect("there is no slope line before wiring", curve.plot.slope_line.size(), 0)
	var minus: DialView = add_with_mouse(0)
	var opposite := add_with_mouse(1)
	var change := add_with_mouse(2)
	var ten: DialView = add_with_mouse(0)
	var slope := add_with_mouse(1)
	await drag_wire(input_view(0), opposite.input_ports[0])
	await drag_wire(minus, opposite.input_ports[1])
	await drag_wire(opposite, change.input_ports[0])
	await drag_wire(input_view(1), change.input_ports[1])
	await drag_wire(change, slope.input_ports[0])
	await drag_wire(ten, slope.input_ports[1])
	await drag_wire(slope, output_view(0).input_ports[0])
	type_setting(minus, "-1")
	type_setting(ten, "-10")
	player.click(player.center(level.run_button))
	expect("a slope with the wrong sign is explained", level.message.text,
		"Case 1: the slope should be −3.9, but yours is 3.9. Turning the dial up makes the error fall"
		+ " here, so the slope has to be below 0. Yours says the error rises.")
	expect("the wrong slope tilts the line up", tilt(curve.plot.slope_line) > 0, true)
	await picture("slope-wrong")
	type_setting(ten, "10")
	expect("the right slope tilts the line down", tilt(curve.plot.slope_line) < 0, true)

	var grip := player.center(curve.dial.knob)
	player.move_mouse(grip)
	player.set_button(grip, true)
	player.move_mouse(grip + Vector2(0, -200), true)
	expect("the marker follows the dial while it turns", curve.plot.marker, Vector2(7, 12.5))
	player.set_button(grip + Vector2(0, -200), false)
	expect("the error follows the dial", curve.error.text, "Error 12.5")
	expect("the board follows the dial", output_view(0).value_labels[0].text, "6.1")
	expect("a setting of the player's own is no case", card(0).button_pressed, false)
	reach(curve.dial.knob)
	player.press(KEY_PAGEDOWN)
	expect("the marker follows the keyboard", curve.plot.marker, Vector2(6, 7.5))
	reach(curve.dial.field)
	player.type("99")
	player.press(KEY_ENTER)
	expect("a setting out of reach is refused", board.status.text, "A dial only goes from −10 to 10.")
	player.type("-4")
	player.press(KEY_ENTER)
	expect("a typed setting moves the marker", curve.plot.marker, Vector2(-4, 67.5))
	player.click(player.center(card(1)))
	expect("choosing a case moves the marker", curve.plot.marker, Vector2(7, 12.5))
	expect("choosing a case turns the dial", curve.dial.field.text, "7")
	player.click(player.center(level.run_button))
	expect("the slope unlocks the Nudge tool", level.message.text.contains("Nudge is now in your toolbox"), true)
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the curve fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	await picture("slope-solved-small")
	expect("the whole curve is in view", main.get_global_rect().encloses(curve.get_global_rect()), true)
	expect("the level text keeps some room", level.brief.size.y > 200, true)


func check_steps() -> void:
	await scroll_page_to(level.next_button)
	player.click(player.center(level.next_button))
	await enter_level()
	await resize_game(ROOMY_WINDOW)
	expect("the step level opens next", level.title.text, "1.2 How big a step?")
	expect("the bottom is no secret", card(0).text.ends_with("bottom 4\nafter 10 steps –"), true)
	var plot := level.curve.plot
	expect("there are no steps before wiring", plot.steps.size(), 1)
	var size: DialView = add_with_mouse(0)
	var product := add_with_mouse(1)
	var sum := add_with_mouse(2)
	await drag_wire(input_view(1), product.input_ports[0])
	await drag_wire(size, product.input_ports[1])
	await drag_wire(input_view(0), sum.input_ports[0])
	await drag_wire(product, sum.input_ports[1])
	await drag_wire(sum, output_view(0).input_ports[0])
	type_setting(size, "-0.1")
	expect("ten steps show on the curve", plot.steps.size(), 11)
	player.click(player.center(level.run_button))
	expect("steps that crawl are explained", level.message.text.contains("too small to get there"), true)
	await picture("steps-crawl")
	type_setting(size, "-1")
	player.click(player.center(level.run_button))
	expect("steps that overshoot are explained", level.message.text.contains(
		"Step 1 jumped over the bottom, from −6 to 13.9."), true)
	await picture("steps-overshoot")
	type_setting(size, "-0.3")
	expect("good steps end near the bottom", absf(plot.steps[-1].x - 4) < 0.25, true)
	level.curve.turn(9.5)
	expect("steps start from the dial", plot.steps[0].x, 9.5)
	player.click(player.center(level.run_button))
	expect("a good step size unlocks Step", level.message.text.contains("Step is now in your toolbox"), true)

	player.click(player.center(level.next_button))
	await enter_level()
	var titles := titles_offered()
	var step: BuiltView = add_with_mouse(titles.find("Step"))
	for slot in 2:
		await drag_wire(input_view(slot), step.input_ports[slot])
	await drag_wire(step, output_view(0).input_ports[0])
	type_dials(step, ["0.3"])
	expect("the player's Step matches the wiring", output_view(0).value_labels[0].text, "−0.03")
	expect("the dots of a Step do not touch", step.input_ports[0].get_rect().intersects(
		step.input_ports[1].get_rect()), false)
	player.click(player.center(step.open_button))
	expect("a Step opens with its wiring", level.opened_board.parts.get_child_count(), 3)
	expect("the dial can't be turned behind an opened part", level.curve.is_visible_in_tree(), false)
	player.click(player.center(level.close_button))
	expect("the curve returns with the board", level.curve.is_visible_in_tree(), true)
	var nudge := add_with_mouse(titles.find("Nudge"))
	expect("Step and Nudge fit side by side", overlapping_parts(), 0)
	await picture("step-and-nudge")
	await drag_wire(input_view(0), nudge.input_ports[0])
	await drag_wire(input_view(1), nudge.input_ports[1])
	expect("a Nudge measures ten times the change", nudge.value_labels[0].text, "−139")


func check_slopes_challenge() -> void:
	await start_game(write_levels(levels_with_slopes_challenge()), new_save_path())
	expect("the slopes challenge says what it skips", main.map.cards[0].text,
		"Skip challenge: Slopes and steps\nOptional: skips 2.1 and 2.2")
	expect("every card is as tall as its neighbors", main.map.cards.map(
		func(shown: LevelCard) -> float: return shown.size.y
	), [LevelCard.EXTENT.y, LevelCard.EXTENT.y, LevelCard.EXTENT.y, LevelCard.EXTENT.y])
	await picture("slopes-challenge-map")
	await choose_level(0)
	expect("the challenge gives the errors and no slope", card(0).text,
		"Case 1\nsetting\u00a05, error\u00a066, nudged error\u00a067.61\nbottom −3\nafter 10 steps –")
	var plot := level.curve.plot
	expect("the marker starts at the challenge's case 1", plot.marker, Vector2(5, 66))
	var titles := titles_offered()
	var several := add_with_mouse(titles.find("Several dials"))
	for slot in 3:
		await drag_wire(input_view(slot), several.input_ports[slot])
	await drag_wire(several, output_view(0).input_ports[0])
	type_dials(several, ["1", "0.3", "-0.3"])
	player.click(player.center(level.run_button))
	expect("a change that was never turned into a slope crawls", level.message.text.contains(
		"too small to get there"), true)
	type_dials(several, ["1", "3", "-3"])
	expect("the board turns two errors into the next setting", output_view(0).value_labels[0].text, "0.17")
	expect("the challenge shows ten steps on the curve", plot.steps.size(), 11)
	player.click(player.center(level.run_button))
	expect("the slopes challenge gives both parts", level.message.text.ends_with(
		"Nudge is now in your toolbox. Step is now in your toolbox."), true)
	await picture("slopes-challenge-solved")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the slopes challenge fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("the challenge's whole curve is in view", main.get_global_rect().encloses(
		level.curve.get_global_rect()), true)
	expect("the challenge's text keeps some room", level.brief.size.y > 200, true)
	await picture("slopes-challenge-small")
	await scroll_page_to(level.next_button)
	player.click(player.center(level.next_button))
	await enter_level()
	expect("the slopes challenge leads to 2.3", level.title.text, "2.3 Pass it on")
	expect("2.3 offers the skipped parts", titles_offered(), ["Nudge", "Step"])
	player.click(player.center(level.map_button))
	await process_frame
	await process_frame
	expect("2.1 and 2.2 stay playable", main.map.cards.map(
		func(shown: LevelCard) -> String: return shown.text.get_slice("\n", 1)
	), ["Passed", "Skipped, ready to play", "Skipped, ready to play", "Play next"])


func check_backward_parts() -> void:
	await start_game(write_levels(levels_with_blame()), new_save_path())
	await choose_level(0)
	expect("blame passes back first", level.title.text, "1.1 Pass it on")
	expect("an output for blame shows a diamond before wiring", output_view(0).input_ports[0].is_blame, true)
	expect("an empty board says how to begin", board.empty_hint.visible, true)
	await picture("empty-board")
	await drag_wire(input_view(0), output_view(0).input_ports[0])
	await drag_wire(input_view(2), output_view(1).input_ports[0])
	player.click(player.center(level.run_button))
	expect("passing on the wrong number is explained", level.message.text,
		"Case 1: raising a by 1 changes the error by 2, but your board says 3. That is too much blame for a.")
	key_wire(input_view(2), output_view(0).input_ports[0])
	expect("the advice to add a part makes way for wires", board.empty_hint.visible, false)
	await picture("blame-passed")
	player.click(player.center(level.run_button))
	expect("two wires unlock the backward side of Add", level.message.text.contains(
		"Add, backward is now in your toolbox"), true)

	player.click(player.center(level.next_button))
	await enter_level()
	var back: BuiltView = add_titled("Add, backward")
	await drag_wire(input_view(2), back.input_ports[0])
	await drag_wire(back, output_view(0).input_ports[0])
	expect("the first output is wired by mouse", output_view(0).value_labels[0].text, "2")
	key_wire(back, output_view(1).input_ports[0], 1)
	expect("the second output is wired by keyboard", wires_into(output_view(1)), [[back.node_id, 1]])
	await drag_wire(back, output_view(0).input_ports[0], 1)
	expect("the second output is wired by mouse", wires_into(output_view(0)), [[back.node_id, 1]])
	key_wire(back, output_view(0).input_ports[0])
	expect("the first output is wired by keyboard", wires_into(output_view(0)), [[back.node_id, 0]])
	await drag_wire(back, back.input_ports[0], 1)
	expect("a loop from the second output is refused", board.status.text.contains("loop"), true)
	expect("each output is named aloud", back.accessibility_name,
		"Add, backward, blame for a 2, blame for b 2")
	player.click(player.center(back.open_button))
	expect("a backward part opens to its wiring", level.inside_caption.text,
		"Your wiring from 1.1, with the numbers reaching this part now.")
	expect("the opened wiring passes the blame on", ends_inside(), ["2", "2"])
	player.press(KEY_ESCAPE)
	await restart()
	await choose_level(1)
	expect("each output keeps its wire after a restart", [
		wires_into(output_view(0))[0][1], wires_into(output_view(1))[0][1]
	], [0, 1])
	await solve_with_mouse()

	player.click(player.center(level.next_button))
	await enter_level()
	expect("blame begins next", level.title.text, "1.3 Where blame begins")
	var minus: DialView = add_with_mouse(0)
	var opposite := add_with_mouse(1)
	var miss := add_with_mouse(2)
	await drag_wire(input_view(1), opposite.input_ports[0])
	await drag_wire(minus, opposite.input_ports[1])
	await drag_wire(input_view(0), miss.input_ports[0])
	await drag_wire(opposite, miss.input_ports[1])
	await drag_wire(miss, output_view(0).input_ports[0])
	type_setting(minus, "-1")
	player.click(player.center(level.run_button))
	expect("half the blame is explained", level.message.text,
		"Case 1: the blame for guess should be 6, but yours is 3. That is too little blame for guess.")
	expect("a plain value becomes blame at the output", [
		miss.output_ports[0].is_blame, output_view(0).input_ports[0].is_blame
	], [false, true])
	var two: DialView = add_with_mouse(0)
	var doubled := add_with_mouse(1)
	await drag_wire(miss, doubled.input_ports[0])
	await drag_wire(two, doubled.input_ports[1])
	await drag_wire(doubled, output_view(0).input_ports[0])
	type_setting(two, "2")
	player.click(player.center(level.run_button))
	expect("the first blame unlocks the backward side of Error", level.message.text.contains(
		"Error, backward is now in your toolbox"), true)
	await picture("blame-begins")

	player.click(player.center(level.next_button))
	await enter_level()
	var product_back: BuiltView = add_titled("Multiply, backward")
	var error_back: BuiltView = add_titled("Error, backward")
	for slot in 3:
		await drag_wire(input_view(slot), product_back.input_ports[slot])
	for slot in 2:
		await drag_wire(product_back, output_view(slot).input_ports[0], slot)
		await drag_wire(input_view(slot), error_back.input_ports[slot])
	expect("Multiply, backward sends out both blames", [
		output_view(0).value_labels[0].text, output_view(1).value_labels[0].text
	], ["10", "6"])
	expect("Error, backward starts blame from plain values", [
		error_back.value_labels[0].text, error_back.output_ports[0].is_blame
	], ["−4", true])
	expect("backward parts fit side by side", overlapping_parts(), 0)
	await picture("backward-parts")
	for part: BuiltView in [product_back, error_back]:
		expect("the title of %s leaves room to open it" % part.title,
			part.title_label.get_rect().end.x < part.open_button.position.x, true)
	player.click(player.center(product_back.open_button))
	expect("Multiply, backward opens to its wiring", ends_inside(), ["10", "6"])
	await picture("multiply-backward-opened")
	player.click(player.center(level.close_button))
	player.click(player.center(error_back.open_button))
	expect("Error, backward opens to its wiring", ends_inside(), ["−4"])
	player.click(player.center(level.close_button))
	player.click(player.center(level.run_button))
	expect("the backward part solves its own level", main.campaign.is_solved(3), true)
	await resize_game(Main.SMALLEST_WINDOW)
	expect("backward parts fit the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	product_back.place(board.free_place(product_back))
	for end: NodeView in [input_view(0), output_view(0)]:
		expect("a backward part fits between the ends", end.get_rect().intersects(product_back.get_rect()), false)


func check_chain() -> void:
	await start_game(write_levels(levels_with_chain()), new_save_path())
	await choose_level(0)
	await solve_with_mouse()
	player.click(player.center(level.next_button))
	await enter_level()
	await resize_window(LAPTOP_WINDOW)
	expect("the chain opens next", level.title.text, "1.2 The chain")
	expect("the chain is played with the whole toolbox", titles_offered().size(), 15)
	var first: BuiltView = add_titled("Error, backward")
	var sum: BuiltView = add_titled("Add, backward")
	var total: BuiltView = add_titled("Total, backward")
	var products: BuiltView = add_titled("Multiply, backward")
	expect("the whole chain fits side by side", overlapping_parts(), 0)
	expect("a supplied backward part can't be opened", total.open_button.visible, false)
	await drag_wire(input_view(2), first.input_ports[0])
	await drag_wire(input_view(3), first.input_ports[1])
	await drag_wire(first, sum.input_ports[0])
	await drag_wire(sum, output_view(1).input_ports[0], 1)
	await drag_wire(sum, output_view(0).input_ports[0])
	expect("one number is refused where every dial needs blame", board.status.text,
		"This output takes a list of 3, but it would get a single number.")
	await drag_wire(input_view(0), products.input_ports[0])
	await drag_wire(input_view(1), products.input_ports[1])
	await drag_wire(sum, products.input_ports[2])
	expect("one number is refused for a list of products", board.status.text.contains(
		"it would get a list of 3 and a single number"), true)
	await drag_wire(products, output_view(0).input_ports[0], 1)
	player.click(player.center(level.run_button))
	expect("a missing link names the dials without blame", level.message.text,
		"Nothing is reaching “blame for dials” yet, so dial 1, dial 2, and dial 3 get no blame.")
	await picture("chain-missing-link")
	await drag_wire(sum, total.input_ports[0])
	expect("Total, backward gives every place the same blame", total.value_labels[0].text, "[2, 2, 2]")
	key_wire(total, products.input_ports[2])
	expect("blame reaches every dial and the start", [
		output_view(0).value_labels[0].text, output_view(1).value_labels[0].text
	], ["[8, 20, 10]", "2"])
	for case_index in VISIBLE_AND_GENERATED_CASES:
		level.show_case(case_index)
		await process_frame
		expect("no text overlaps in case %d" % (case_index + 1), crowded_views(), [])
	level.show_case(CASE_WITH_LONG_LISTS)
	await picture("chain-long-lists")
	level.show_case(0)
	await process_frame
	expect("a list lines up with the numbers above it",
		gap_between_right_edges(products.value_labels[1], first.value_labels[0]), 0.0)
	await picture("chain-wired")
	board.unplug(products.input_ports[0])
	board.unplug(products.input_ports[1])
	board.unplug(products.input_ports[2])
	await process_frame
	expect("an emptied list keeps its place",
		gap_between_right_edges(products.value_labels[1], first.value_labels[0]), 0.0)
	for slot in 2:
		await drag_wire(input_view(slot), products.input_ports[slot])
	await drag_wire(total, products.input_ports[2])
	player.click(player.center(level.run_button))
	expect("the chain unlocks the backward side of a Neuron", level.message.text.contains(
		"Neuron, backward is now in your toolbox"), true)

	player.click(player.center(card(0)))
	player.click(player.center(products.open_button))
	expect("a part fed by lists opens to their first place", level.inside_caption.text,
		"Your wiring from 1.1, used once for each place in the lists. This is the first place.")
	expect("the first place inside matches the lists", ends_inside(), ["3", "8"])
	player.click(player.center(level.close_button))
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the chain fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	await picture("chain-small")


func check_reusing_chain() -> void:
	await resize_window(LAPTOP_WINDOW)
	player.click(player.center(level.next_button))
	await enter_level()
	var first: BuiltView = add_titled("Error, backward")
	var neuron: BuiltView = add_titled("Neuron, backward")
	await drag_wire(input_view(2), first.input_ports[0])
	await drag_wire(input_view(3), first.input_ports[1])
	await drag_wire(input_view(0), neuron.input_ports[0])
	await drag_wire(first, neuron.input_ports[1])
	for slot in 2:
		await drag_wire(neuron, output_view(slot).input_ports[0], slot)
	expect("Neuron, backward gives the same blame as the chain", [
		output_view(0).value_labels[0].text, output_view(1).value_labels[0].text
	], ["[8, 20, 10]", "2"])
	expect("its list and its number have wires of their own", list_lengths().count(3), 2)
	await process_frame
	expect("no text overlaps in Neuron, backward", crowded_views(), [])
	await picture("neuron-backward")
	player.click(player.center(neuron.open_button))
	expect("Neuron, backward opens to the chain", level.inside_caption.text,
		"Your wiring from 1.2, with the numbers from its case 1.")
	expect("the opened chain shows case 1", ends_inside(), ["[8, 20, 10]", "2"])
	await picture("neuron-backward-opened")
	await resize_window(Vector2(Main.SMALLEST_WINDOW))
	expect("a wide wiring inside fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	var inside := level.opened_board.scroll
	player.turn_wheel(player.center(inside), MOUSE_BUTTON_WHEEL_DOWN)
	var turned_to := inside.scroll_horizontal
	reach(inside)
	player.press(KEY_RIGHT)
	expect("a wide wiring inside can be looked at with the wheel and the keyboard",
		[turned_to > 0, inside.scroll_horizontal > turned_to], [true, true])
	await picture("neuron-backward-opened-smallest")
	await resize_window(LAPTOP_WINDOW)
	player.click(player.center(level.close_button))
	player.click(player.center(level.run_button))
	expect("Neuron, backward solves its own level", main.campaign.is_solved(2), true)


func check_two_roads() -> void:
	await start_game(write_levels(levels_with_roads()), new_save_path())
	await choose_level(0)
	expect("the split opens", level.title.text, "1.1 Two roads")
	var on_road_a := add_titled("Multiply ×")
	var on_road_b := add_titled("Multiply ×")
	for slot in 2:
		await drag_wire(input_view(slot), on_road_a.input_ports[slot])
		await drag_wire(input_view(2 + slot), on_road_b.input_ports[slot])
	await drag_wire(on_road_a, output_view(0).input_ports[0])
	player.click(player.center(level.run_button))
	expect("one road alone names the lost blame", level.message.text,
		"Case 1: the blame for dial should be 10, but yours is 6. "
		+ "That is only the blame from road A. The blame from road B, 4, got lost.")
	await picture("roads-one-lost")
	await drag_wire(on_road_b, output_view(0).input_ports[0])
	player.click(player.center(level.run_button))
	expect("the last road alone names the lost blame", level.message.text,
		"Case 1: the blame for dial should be 10, but yours is 4. "
		+ "That is only the blame from road B. The blame from road A, 6, got lost.")
	var sum := add_titled("Add +")
	await drag_wire(on_road_a, sum.input_ports[0])
	await drag_wire(on_road_b, sum.input_ports[1])
	await drag_wire(sum, output_view(0).input_ports[0])
	expect("both roads add up", output_view(0).value_labels[0].text, "10")
	for case_index in VISIBLE_AND_GENERATED_CASES:
		level.show_case(case_index)
		await process_frame
		expect("no text overlaps in case %d" % (case_index + 1), crowded_views(), [])
	level.show_case(0)
	expect("names of inputs stay clear of their dots", board.inputs.get_children().filter(
		func(end: NodeView) -> bool:
			return text_box(end.title_label).end.x > end.size.x - Port.MARK_RADIUS
	), [])
	player.click(player.center(level.run_button))
	expect("the sum unlocks the backward side of Split", level.message.text.contains(
		"Split, backward is now in your toolbox"), true)
	await picture("roads-joined")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("both roads fit the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	for index in 3:
		expect("inputs stay apart in the smallest window",
			input_view(index).get_rect().intersects(input_view(index + 1).get_rect()), false)
	await picture("roads-small")


func check_reusing_split() -> void:
	await resize_window(LAPTOP_WINDOW)
	player.click(player.center(level.next_button))
	await enter_level()
	var on_road_a := add_titled("Multiply ×")
	var on_road_b := add_titled("Multiply ×")
	on_road_a.place(Vector2(ROADS_LEFT, on_road_a.position.y))
	on_road_b.place(Vector2(ROADS_LEFT, on_road_b.position.y))
	var split: BuiltView = add_titled("Split, backward")
	expect("both roads and the Split fit side by side", overlapping_parts(), 0)
	for slot in 2:
		await drag_wire(input_view(slot), on_road_a.input_ports[slot])
		await drag_wire(input_view(2 + slot), on_road_b.input_ports[slot])
	await drag_wire(on_road_a, split.input_ports[0])
	key_wire(on_road_b, split.input_ports[1])
	await drag_wire(split, output_view(0).input_ports[0])
	expect("Split, backward adds up both roads", [
		split.value_labels[0].text, split.output_ports[0].is_blame, output_view(0).value_labels[0].text
	], ["10", true, "10"])
	await process_frame
	expect("no text overlaps in Split, backward", crowded_views(), [])
	await picture("split-backward")
	player.click(player.center(split.open_button))
	expect("Split, backward opens to its wiring", level.inside_caption.text,
		"Your wiring from 1.1, with the numbers from its case 1.")
	expect("the opened Split shows case 1", ends_inside(), ["10"])
	await picture("split-backward-opened")
	player.click(player.center(level.close_button))
	player.click(player.center(level.run_button))
	expect("Split, backward solves its own level", main.campaign.is_solved(1), true)


func check_loop_by_mouse() -> void:
	await start_game(write_levels(levels_with_loop()), new_save_path())
	await choose_level(0)
	var loop := level.loop
	expect("the loop level opens", level.title.text, "1.1 The loop")
	expect("there is no board to wire", board.is_visible_in_tree(), false)
	player.click(player.center(level.run_button))
	expect("an empty loop says so", level.message.text, "There are no steps in the loop yet.")
	for step: String in ["turn", "blame", "guess"]:
		player.click(player.center(loop.step_buttons[step]))
	expect("steps join at the end", loop.order(), PackedStringArray(["turn", "blame", "guess"]))
	expect("a used step can't be added twice", loop.step_buttons.turn.disabled, true)
	player.click(player.center(level.run_button))
	expect("blame without a guess stops the first round", loop_table(), [
		["Start", "100"], ["Round 1", "dial 0", "no guess yet"]
	])
	await picture("loop-no-guess")

	drag_card(loop.track.cards[0], 2)
	expect("a dragged step lands where it is dropped", loop.order(), PackedStringArray(["blame", "guess", "turn"]))
	expect("moving a step clears the last run", [loop.rows.get_child_count(), level.message.text], [0, ""])
	var held: StepCard = loop.track.cards[1]
	var grip := player.center(held)
	player.move_mouse(grip)
	player.set_button(grip, true)
	player.move_mouse(grip - Vector2(150, 0), true)
	expect("the other steps make room while one is dragged", loop.order(),
		PackedStringArray(["guess", "blame", "turn"]))
	expect("a step still in hand is not saved yet", main.campaign.loop_steps(0),
		PackedStringArray(["blame", "guess", "turn"]))
	player.set_button(grip - Vector2(150, 0), false)
	expect("letting go saves the order", main.campaign.loop_steps(0), loop.order())
	expect("letting go lines the steps up", loop.track.cards.map(
		func(card: StepCard) -> float: return card.position.x
	), range(3).map(LoopTrack.left_of))

	player.click(player.center(level.run_button))
	expect("old blame is seen piling up", loop_table().slice(0, 4), [
		["Start", "100"],
		["Round 1", "guess 0", "blame −40", "dial 4", "4"],
		["Round 2", "guess 8", "blame −48", "dial 8.8", "57.76"],
		["Round 3", "guess 17.6", "blame −17.6", "dial 10.56", "123.65"],
	])
	var second_round: RoundRow = loop.rows.get_child(2)
	expect("the old and new blame are both shown", second_round.notes[1].text, "−40 − 8")
	expect("the message names the old blame", level.message.text.contains(
		"the new blame was −8, but −40 from round 1 was still there"), true)
	expect("the level is not solved", main.campaign.is_solved(0), false)
	await process_frame
	expect("a bigger error has a longer bar", loop.rows.get_child(3).bar().size.x
		> second_round.bar().size.x, true)
	expect("no text overlaps in the table", crowded_rows(), [])
	await picture("loop-piling-up")

	await resize_game(Main.SMALLEST_WINDOW)
	player.click(player.center(loop.step_buttons.clear))
	await process_frame
	level.work.ensure_control_visible(level.run_button)
	await process_frame
	player.click(player.center(level.run_button))
	await process_frame
	await process_frame
	expect("the verdict is in view after a run", level.work.get_global_rect().encloses(
		level.message.get_global_rect()), true)
	expect("a working loop brings the error down", loop_table().map(
		func(row: Array) -> String: return row[-1]
	), ["100", "4", "0.16", "0.01", "0", "0", "0"])
	expect("a working loop unlocks the Trainer", level.message.text.ends_with(
		"Trainer is now in your toolbox."), true)
	expect("the loop fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("no text overlaps with every step", crowded_rows(), [])
	expect("every error and its bar fit the smallest window", loop.rows.get_children().all(
		func(row: RoundRow) -> bool: return maxf(row.bar().end.x, text_box(row.error).end.x) <= row.size.x
	), true)
	await picture("loop-solved-small")
	drag_card(loop.track.cards[2], 1)
	drag_card(loop.track.cards[3], 2)
	expect("two drags put Blame last", loop.order(), PackedStringArray(["guess", "turn", "clear", "blame"]))
	level.run()
	await process_frame
	await process_frame
	expect("blame from an old guess is marked", loop.rows.get_child(2).notes[3].text, "from old guess")
	expect("the longest note fits beside the error", loop.rows.get_children().filter(
		func(row: RoundRow) -> bool:
			return row.notes.any(func(note: Label) -> bool:
				return note.text != "" and text_box(note).end.x > row.error_left)
	), [])
	await picture("loop-old-guess")
	drag_card(loop.track.cards[3], 1)
	await resize_game(ROOMY_WINDOW)
	await picture("loop-solved")
	player.click(player.center(loop.track.cards[3].remove_button))
	expect("a removed step goes back above the loop", [loop.order().size(), loop.step_buttons.clear.disabled],
		[3, false])

	await restart()
	expect("the Trainer is on the map", parts_on_map(), ["Trainer"])
	await choose_level(0)
	expect("the order survives a restart", level.loop.order(), PackedStringArray(["guess", "blame", "turn"]))
	expect("a solved loop opens the next level", level.next_button.visible, true)


func check_loop_by_keyboard() -> void:
	await start_game(write_levels(levels_with_loop()), new_save_path())
	await choose_level(0)
	var loop := level.loop
	for step: String in ["blame", "clear", "guess", "turn"]:
		reach(loop.step_buttons[step])
		expect("help says how to add a step", loop.help.text, LoopPanel.HELP_ADD)
		player.press(KEY_ENTER)
		expect("a new step is focused", root.gui_get_focus_owner(), loop.track.cards[-1])
	expect("help says how to move a step", loop.help.text, LoopPanel.HELP_CARD)
	var guess: StepCard = loop.track.cards[2]
	reach(guess)
	for press in 3:
		player.press(KEY_LEFT)
	expect("arrow keys stop at the start of the loop", loop.order(),
		PackedStringArray(["guess", "blame", "clear", "turn"]))
	expect("a moved step stays focused", root.gui_get_focus_owner(), guess)
	expect("arrow keys save the order", main.campaign.loop_steps(0), loop.order())
	reach(level.run_button)
	player.press(KEY_ENTER)
	expect("blame cleared too early is explained", level.message.text,
		"Clear sets the blame back to 0 before Turn gets to use it. Turn always finds 0,"
		+ " so the dial stays at 0 and the error stays at 100.")
	reach(loop.track.cards[2])
	player.press(KEY_DELETE)
	expect("Delete takes a step out", loop.order(), PackedStringArray(["guess", "blame", "turn"]))
	expect("the step can be added again at once", loop.step_buttons.clear.has_focus(true), true)
	player.press(KEY_ENTER)
	reach(level.run_button)
	player.press(KEY_ENTER)
	expect("a loop can be solved by keyboard", main.campaign.is_solved(0), true)

	var obstacle := main.save_path.get_basename() + ".unfinished"
	DirAccess.make_dir_absolute(obstacle)
	level.reset.confirmed.emit()
	expect("a failed reset is reported beside the loop", loop.status.is_visible_in_tree()
		and loop.status.text.contains("could not be saved"), true)
	expect("a failed reset keeps the loop", loop.order().size(), 4)
	DirAccess.remove_absolute(obstacle)
	reach(level.reset.ask_button)
	player.press(KEY_ENTER)
	expect("the warning is about the loop", level.reset.warning_label.text, LevelView.LOOP_RESET_WARNING)
	reach(level.reset.confirm_button)
	player.press(KEY_ENTER)
	await enter_level()
	expect("resetting empties the loop", level.loop.order().size(), 0)
	expect("resetting takes the Trainer back", main.campaign.toolbox_titles().size(), 0)
	for press in 2:
		ScreenReader.use(level.loop.step_buttons.guess, CLICK)
		expect("a screen reader adds a step only once", level.loop.order(), PackedStringArray(["guess"]))


func check_training() -> void:
	await open_training()
	var panel := level.training_panel
	expect("training opens last", level.title.text, "2.9 Hands off")
	expect("the score to beat is the one from 1.7", level.error_goal.text,
		"Get it below 0.2811, your best from 1.7")
	player.click(player.center(level.run_button))
	expect("an unwired machine is not trained", level.message.text, "Nothing is reaching “guess” yet.")
	expect("a refused machine stays unlocked", [board.is_locked, level.run_button.text], [false, "Train"])
	var neuron := await wire_neuron()

	player.click(player.center(level.run_button))
	expect("the button offers a pause", level.run_button.text, "Pause")
	await wait_for_training_to_end()
	expect("a step size that is too big is explained", level.message.text.begins_with(
		"The error ran away to 7.2e4 in 2 rounds, so training stopped. The step size is probably too big"
	), true)
	expect("the last usable dials are back on the board", settings_of(neuron), [0.0, 0.0, 0.0, 0.0])
	expect("the board can be changed again", board.is_locked, false)
	await picture("training-ran-away")

	type_into(panel.step_size, "0")
	expect("a step size of 0 is refused", board.status.text,
		"The step size has to be above 0 and at most 10.")
	expect("a refused step size changes nothing", panel.step_size.text, "0.1")
	type_into(panel.step_size, "0.02")
	type_into(panel.rounds, "2000")
	expect("the refusal goes once a number works", board.status.text, "")
	player.click(player.center(level.run_button))
	expect("an old result is cleared", level.message.text, "")
	var errors: Array[float] = []
	var dials := []
	var frames := 0
	sounds_heard()
	var heard_while_training := []
	while panel.is_training():
		heard_while_training.append_array(sounds_heard())
		errors.append(level.level.average_error_text(board.board).to_float())
		dials.append(neuron.dials[0].field.text)
		if frames == 3:
			await picture("training")
		frames += 1
		await process_frame
	expect("training is silent until it ends", [heard_while_training, sounds_heard()], [[], [Sounds.Effect.PASSED]])
	expect("training spans many frames", frames > 20, true)
	var falling := errors.duplicate()
	falling.sort()
	falling.reverse()
	expect("the error is seen falling", [errors == falling, errors[0] > errors[-1]], [true, true])
	expect("the dials are seen turning", dials[0] == dials[-1], false)
	expect("Babbage beats the player", level.message.text,
		"In 2000 rounds the average error went from 87.0921 to 0.2611. That is below 0.2811, your best"
		+ " from 1.7. You used the fewest parts possible: 1.")
	expect("beating the player solves the level", main.campaign.is_solved(TRAINING), true)
	expect("the plot covers the whole run", [panel.plot.errors[-1].x, panel.plot.rounds], [2000.0, 2000])
	expect("the error stays below its legend",
		heights_of(panel.plot.errors).min() >= panel.plot.room().position.y, true)
	await picture("training-solved")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("training fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	for shown: Control in [panel.step_size, panel.rounds, panel.plot, panel.progress]:
		expect("the training settings fit beside the board",
			main.get_global_rect().encloses(shown.get_global_rect()), true)


func check_training_lock() -> void:
	await open_training()
	var panel := level.training_panel
	var neuron := await wire_neuron()
	type_into(panel.step_size, "0.02")
	type_into(panel.rounds, "5000")
	var knob := player.center(neuron.dials[0].knob)
	reach(level.run_button)
	player.move_mouse(knob)
	player.set_button(knob, true)
	level.run_button.grab_focus()
	player.press(KEY_ENTER)
	await wait_for_round(5)
	expect_screen_reader_changes_nothing(neuron)
	player.press(KEY_ENTER)
	expect("the button pauses training", [panel.is_paused(), level.run_button.text], [true, "Resume"])
	var paused_at := panel.training.rounds_done()
	var locked := everything_locked(neuron)
	for frame in 5:
		await process_frame
	expect("a paused training stands still", panel.training.rounds_done(), paused_at)
	expect("the progress says so", panel.progress.text, "Round %d of 5000, paused" % paused_at)

	player.move_mouse(knob + Vector2(0, -80), true)
	expect("a knob held from before training stops turning", everything_locked(neuron), locked)
	player.set_button(knob + Vector2(0, -80), false)
	player.drag(knob, knob + Vector2(0, -80))
	expect("a knob can't be turned", everything_locked(neuron), locked)
	player.drag(neuron.global_position + Vector2(100, 12), neuron.global_position + Vector2(160, 60))
	expect("a part can't be moved", everything_locked(neuron), locked)
	player.click(player.center(neuron.remove_button))
	player.click(player.center(board.toolbox.row_buttons[0]))
	expect("parts can't be added or removed", everything_locked(neuron), locked)
	await drag_wire(input_view(0), output_view(0).input_ports[0])
	player.click(player.center(output_view(0).input_ports[0]))
	expect("wires can't be changed", everything_locked(neuron), locked)
	var fields: Array[NumberField] = [neuron.dials[1].field, panel.step_size, panel.rounds]
	var numbers := fields.map(func(field: NumberField) -> String: return field.text)
	for field in fields:
		player.click(player.center(field))
		player.type("7")
	expect("numbers can't be typed",
		fields.map(func(field: NumberField) -> String: return field.text), numbers)
	player.click(player.center(level.reset.ask_button))
	expect("the level can't be reset", level.reset.choices.is_visible_in_tree(), false)
	var focused := {}
	level.run_button.grab_focus()
	for press in 40:
		player.press(KEY_TAB)
		focused[root.gui_get_focus_owner()] = true
	for locked_part: Control in [board, panel, level.reset]:
		expect("Tab stays out of what is locked", focused.keys().any(
			func(control: Control) -> bool: return locked_part.is_ancestor_of(control)), false)
	expect("the board says it is locked", board.help.text, BoardView.HELP_LOCKED)
	player.click(player.center(card(2)))
	expect("another case can still be looked at", input_view(0).value_labels[0].text, "[3, 5, 1]")
	ScreenReader.use(card(0), CLICK)
	expect("a screen reader can look at a case too", [level.shown_case, card(0).button_pressed], [0, true])
	expect("looking at a case changes nothing", everything_locked(neuron), locked)
	expect_screen_reader_changes_nothing(neuron)

	player.click(player.center(level.run_button))
	await wait_for_round(paused_at + 5)
	expect("training goes on after a pause", panel.training.rounds_done() > paused_at, true)
	player.click(player.center(level.stop_button))
	expect("Stop ends training and says how far it got", [
		panel.is_training(), level.message.text.begins_with("In "), level.stop_button.visible
	], [false, true, false])
	var before := neuron.dials[0].field.text
	player.move_mouse(knob)
	player.move_mouse(knob + Vector2(0, -12))
	expect("a knob let go while locked stays let go", neuron.dials[0].field.text, before)
	reach(neuron.dials[0].knob)
	player.press(KEY_PAGEUP)
	expect("the dials turn by hand again", neuron.dials[0].field.text == before, false)
	expect_screen_reader_works_again(neuron)


func expect_screen_reader_works_again(neuron: BuiltView) -> void:
	var panel := level.training_panel
	ScreenReader.use(board.toolbox.row_buttons[0], CLICK)
	expect("a screen reader can add a part", board.parts.get_child_count(), 2)
	var added: PartView = board.parts.get_child(1)
	ScreenReader.use(added.remove_button, CLICK)
	expect("a screen reader can remove a part", board.parts.get_children(), [neuron])
	ScreenReader.use(neuron.dials[1].field, SET_VALUE, "0.5")
	ScreenReader.use(neuron.dials[2].knob, SET_VALUE, 0.25)
	expect("a screen reader can set dials", settings_of(neuron).slice(1, 3), [0.5, 0.25])
	expect("a number typed from outside leaves nothing marked", neuron.dials[1].field.has_selection(), false)
	ScreenReader.use(panel.step_size, SET_VALUE, "0.03")
	expect("a screen reader can type a step size", panel.settings.step_size_text(), "0.03")
	ScreenReader.use(level.reset.ask_button, CLICK)
	expect("a screen reader can ask to reset", level.reset.choices.is_visible_in_tree(), true)
	ScreenReader.use(level.reset.cancel_button, CLICK)
	expect("a screen reader can keep the level", level.reset.choices.is_visible_in_tree(), false)


func expect_screen_reader_changes_nothing(neuron: PartView) -> void:
	var places: Array[Control] = [board, level.training_panel, level.reset]
	var before := [everything_locked(neuron), places.map(numbers_inside)]
	for place in places:
		expect("a screen reader can ask for something in %s" % place.name, use_everything_inside(place) > 0, true)
	expect("a screen reader changes nothing that is locked",
		[everything_locked(neuron), places.map(numbers_inside)], before)
	expect("a screen reader opens nothing that is locked", [
		level.opened_board, level.reset.choices.is_visible_in_tree(), board.toolbox.drawer.visible, board.picked
	], [null, false, false, null])


func use_everything_inside(place: Control) -> int:
	var uses := 0
	for control: Control in place.find_children("*", "Control", true, false):
		if not control.has_method(&"responses"):
			continue
		for action: AccessibilityServer.AccessibilityAction in control.responses():
			ScreenReader.use(control, action, 7.0 if control is DialKnob else "7")
			uses += 1
	return uses


func numbers_inside(place: Control) -> Array:
	return place.find_children("*", "LineEdit", true, false).map(
		func(field: LineEdit) -> String: return field.text
	)


func check_training_restart() -> void:
	await open_training()
	var neuron := await wire_neuron()
	type_into(level.training_panel.step_size, "0.01")
	type_into(level.training_panel.rounds, "5000")
	player.click(player.center(level.run_button))
	await wait_for_round(5)
	expect("nothing is saved in the first moments", saved_dials(), [0.0, 0.0, 0.0, 0.0])
	level.training_panel.seconds_since_save = TrainingPanel.SECONDS_BETWEEN_SAVES
	await process_frame
	expect("training saves its dials while it runs", [
		level.training_panel.is_training(), saved_dials()[0] > 0.0
	], [true, true])
	await wait_for_round(level.training_panel.training.rounds_done() + 5)
	var last_shown := []
	board.tree_exiting.connect(func() -> void: last_shown.append_array(settings_of(neuron)))
	await restart()
	expect("closing the game in the middle of training keeps the dials", saved_dials(), last_shown)
	expect("a training cut short has not solved the level", main.campaign.is_solved(TRAINING), false)

	await choose_level(TRAINING)
	neuron = board.parts.get_child(0)
	expect("the trained dials are on the board", settings_of(neuron), last_shown)
	type_into(level.training_panel.step_size, "0.02")
	type_into(level.training_panel.rounds, "5000")
	player.click(player.center(level.run_button))
	while level.training_panel.training.rounds_done() < 1500:
		await process_frame
	reach(level.map_button)
	sounds_heard()
	player.press(KEY_ENTER)
	await process_frame
	expect("leaving ends training and counts it", main.campaign.is_solved(TRAINING), true)
	expect("leaving in the middle of training is silent", sounds_heard(), [])
	await restart()
	expect("the trained machine survives a restart", main.campaign.is_solved(TRAINING), true)

	main.campaign.reset_level(LOOP)
	await choose_level(TRAINING)
	player.click(player.center(level.run_button))
	expect("training without a Trainer says how to get it back", level.message.text,
		"Training uses your Trainer. Solve 2.8 again to get it back.")


func check_training_by_keyboard() -> void:
	await open_training()
	var first := input_view(0)
	reach(board.toolbox.row_buttons[0])
	player.press(KEY_ENTER)
	var neuron: BuiltView = board.parts.get_child(0)
	key_wire(first, neuron.input_ports[0])
	key_wire(neuron, output_view(0).input_ports[0])
	reach(level.training_panel.step_size)
	player.type("0.02")
	player.press(KEY_ENTER)
	reach(level.run_button)
	player.press(KEY_ENTER)
	await wait_for_round(3)
	player.press(KEY_TAB)
	expect("Stop comes after Pause", root.gui_get_focus_owner(), level.stop_button)
	player.press(KEY_ENTER)
	expect("Stop works by keyboard", level.training_panel.is_training(), false)
	expect("the way to train again is focused", root.gui_get_focus_owner(), level.run_button)
	expect("the button offers to train again", level.run_button.text, "Train")

	player.press(KEY_ENTER)
	await wait_for_round(3)
	player.press(KEY_ENTER)
	expect("the progress says it is paused", level.training_panel.progress.text.ends_with(", paused"), true)
	player.press(KEY_TAB)
	player.press(KEY_ENTER)
	expect("a paused training that is stopped is no longer paused", [
		level.training_panel.is_training(), level.training_panel.progress.text.ends_with(" of 500")
	], [false, true])


func check_bend() -> void:
	await open_bend()
	var panel := level.training_panel
	expect("the bend shows one recipe of each kind", level.cases.get_child_count(), 3)
	expect("the score to beat is the limit", level.error_goal.text, "Get it below 0.05, the limit")
	expect("an unwired machine has no line on the map", [level.map.line.size(), level.map.right_side], [0, ""])
	player.click(player.center(panel.next_seed_button))
	expect("starting dials need dials", [board.status.text, panel.seed_field.text],
		["There are no dials on the board yet.", "none"])

	var neuron := add_titled("Neuron")
	await drag_wire(input_view(0), neuron.input_ports[0])
	await drag_wire(neuron, output_view(0).input_ports[0])
	player.click(player.center(level.run_button))
	await wait_for_training_to_end()
	expect("a machine without a bend is told why it fails", level.message.text.ends_with(
		"No straight line has all the liked recipes on one side."), true)
	expect("a failed machine solves nothing", main.campaign.is_solved(BEND), false)
	expect("its line on the map is straight", [level.map.line.size() > 2, bulge_of_line() < 0.5], [true, true])
	await picture("bend-straight")

	player.click(player.center(neuron.remove_button))
	var parts := await wire_hidden_layer()
	expect("a hidden layer finds room on a desktop screen", overlapping_parts(), 0)
	expect("a Layer has a number for every dial", parts[0].dials.size(), 12)
	player.click(player.center(level.run_button))
	await wait_for_training_to_end()
	expect("dials that start at 0 lead to a dead end", level.message.text.contains(
		"choose “New starting dials” and train again"), true)

	player.click(player.center(panel.next_seed_button))
	expect("new starting dials say their seed", panel.seed_field.text, "1")
	var first := all_settings(parts)
	expect("every dial has moved", first.count(0.0) < 3, true)
	player.click(player.center(panel.next_seed_button))
	expect("each press picks other dials", [panel.seed_field.text, all_settings(parts) == first], ["2", false])
	type_into(panel.seed_field, "1")
	expect("a seed gives the same dials again", all_settings(parts), first)
	expect("no text overlaps with starting dials", crowded_views(), [])
	await picture("bend-start")
	player.click(player.center(level.run_button))
	await wait_for_training_to_end()
	expect("a hidden layer solves the pattern", [main.campaign.is_solved(BEND), level.message.text.contains(
		"That is below 0.05, the limit. You used the fewest parts possible: 3.")], [true, true])
	expect("every recipe is on the right side", level.map.right_side, "24 of 24 right")
	expect("its line on the map bends", bulge_of_line() > 5, true)
	expect("no text overlaps with trained dials", crowded_views(), [])
	expect("Layer and Bend join the toolbox", Array(main.campaign.toolbox_titles()), ["Layer", "Bend", "Trainer"])
	await picture("bend-solved")

	player.click(player.center(card(2)))
	expect("the map follows the case", level.map.shown_case, 2)
	type_into(panel.seed_field, "1")
	expect("Enter on the same seed starts over", all_settings(parts), first)
	expect("starting over keeps the level solved", main.campaign.is_solved(BEND), true)
	await resize_window(LAPTOP_WINDOW)
	await picture("bend-laptop")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the bend fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	for shown: Control in [panel.seed_field, panel.next_seed_button, panel.plot, panel.progress]:
		expect("the starting dials fit beside the board",
			main.get_global_rect().encloses(shown.get_global_rect()), true)
	expect("a whole Layer fits on the smallest board", parts[0].size.y <= board.surface.size.y, true)
	await picture("bend-smallest")


func check_chapter_2_ending() -> void:
	expect("the bend leads to the end of the chapter", level.next_button.text, "End of chapter")
	reach(level.next_button)
	player.press(KEY_ENTER)
	await process_frame
	await process_frame
	var ending := main.ending
	expect("the ending names chapter 2", ending.heading.text, "End of chapter 2")
	expect("Babbage shows all 16 trained dials", ending.figure.knobs.size(), 16)
	var room := Rect2(BabbageFigure.DIALS)
	for knob in ending.figure.knobs:
		var place := ending.figure.dial_rows.get_transform() * knob.get_rect()
		expect("a trained dial fits on Babbage", room.encloses(place), true)
	expect("nothing follows chapter 2 yet", ending.next_button.visible, false)
	expect("the map is the way on", root.gui_get_focus_owner(), ending.map_button)
	await picture("ending-2")


func check_starting_dials_by_keyboard() -> void:
	await open_bend()
	var panel := level.training_panel
	var parts := await wire_hidden_layer()
	reach(panel.next_seed_button)
	player.press(KEY_ENTER)
	var first := all_settings(parts)
	reach(parts[0].dials[4].field)
	player.type("0.25")
	player.press(KEY_ENTER)
	expect("a dial in a Layer can be typed", board.board.setting_of(parts[0].node_id, 4), 0.25)
	type_into(panel.seed_field, "0")
	expect("a seed of 0 is refused", [board.status.text, panel.seed_field.text],
		["The seed needs a whole number from 1 to 9999.", "1"])
	reach(panel.seed_field)
	player.press(KEY_ENTER)
	expect("Enter on the seed picks its dials again", all_settings(parts), first)
	await restart()
	await choose_level(BEND)
	panel = level.training_panel
	parts = board.parts.get_children()
	expect("starting dials survive a restart", all_settings(parts), first)

	reach(level.run_button)
	player.press(KEY_ENTER)
	await wait_for_round(5)
	player.press(KEY_ENTER)
	var paused := all_settings(parts)
	player.click(player.center(panel.next_seed_button))
	player.click(player.center(panel.seed_field))
	player.type("7")
	player.press(KEY_ENTER)
	use_everything_inside(panel)
	expect("starting dials are locked during training", [all_settings(parts), panel.seed_field.text],
		[paused, "none"])
	player.click(player.center(level.stop_button))
	expect("stopping unlocks them", panel.is_training(), false)
	player.click(player.center(panel.next_seed_button))
	expect("they can be picked again", all_settings(parts), first)
	ScreenReader.use(panel.seed_field, SET_VALUE, "7")
	expect("a screen reader can type a seed", [panel.seed_field.text, all_settings(parts) == first], ["7", false])
	ScreenReader.use(panel.next_seed_button, CLICK)
	expect("a screen reader can pick the next seed", panel.seed_field.text, "8")


func open_bend() -> void:
	Engine.time_scale = 1.0
	await start_game(write_levels({
		"2-08.toml": FileAccess.get_file_as_string("res://levels/2-08.toml"),
		"2-10.toml": FileAccess.get_file_as_string("res://levels/2-10.toml").replace(
			'parts = ["layer", "bend"]',
			'parts = ["layer", "bend", "dial", "multiply", "add", "error", "average_error",'
			+ ' "several_dials", "total", "dot", "neuron", "nudge", "step", "add_backward",'
			+ ' "multiply_backward", "error_backward", "total_backward", "neuron_backward",'
			+ ' "split_backward"]'
		),
	}), new_save_path())
	main.campaign.run_loop(LOOP_BEFORE_BEND, PackedStringArray(["guess", "blame", "turn", "clear"]))
	main.map.refresh()
	await resize_window(DESKTOP_WINDOW)
	await choose_level(BEND)
	Engine.time_scale = 4.0


func wire_hidden_layer() -> Array:
	var parts := ["Layer", "Bend", "Neuron"].map(add_titled)
	await drag_wire(input_view(0), parts[0].input_ports[0])
	await drag_wire(parts[0], parts[1].input_ports[0])
	await drag_wire(parts[1], parts[2].input_ports[0])
	await drag_wire(parts[2], output_view(0).input_ports[0])
	return parts


func all_settings(parts: Array) -> Array:
	var settings := []
	for part: PartView in parts:
		for dial in part.dials.size():
			settings.append(board.board.setting_of(part.node_id, dial))
	return settings


func bulge_of_line() -> float:
	var places := level.map.places_of(level.map.line)
	var most := 0.0
	for place in places:
		var along := Geometry2D.get_closest_point_to_segment_uncapped(place, places[0], places[-1])
		most = maxf(most, along.distance_to(place))
	return most


func open_training() -> void:
	Engine.time_scale = 1.0
	var with_neuron := func(file_name: String) -> String:
		return FileAccess.get_file_as_string("res://levels/%s" % file_name).replace(
			"parts = []", 'parts = ["neuron"]'
		)
	await start_game(write_levels({
		"1-07.toml": with_neuron.call("1-07.toml"),
		"2-08.toml": FileAccess.get_file_as_string("res://levels/2-08.toml"),
		"2-09.toml": with_neuron.call("2-09.toml"),
	}), new_save_path())
	main.campaign.run_loop(LOOP, PackedStringArray(["guess", "blame", "turn", "clear"]))
	var by_hand := main.campaign.board(0)
	var neuron := by_hand.add_part("neuron")
	by_hand.add_wire(by_hand.input_nodes()[0], 0, neuron, 0)
	by_hand.add_wire(neuron, 0, by_hand.output_nodes()[0], 0)
	for dial in 4:
		by_hand.turn_dial(neuron, dial, [1.7, -0.3, -0.6, 6.2][dial])
	main.campaign.keep_board(0, by_hand, PackedVector2Array([Vector2.ZERO]))
	main.map.refresh()
	await choose_level(TRAINING)
	Engine.time_scale = 4.0


func wire_neuron() -> BuiltView:
	var neuron: BuiltView = add_with_mouse(0)
	await drag_wire(input_view(0), neuron.input_ports[0])
	await drag_wire(neuron, output_view(0).input_ports[0])
	return neuron


func type_into(field: NumberField, text: String) -> void:
	reach(field)
	player.type(text)
	player.press(KEY_ENTER)


func wait_for_round(round_number: int) -> void:
	while level.training_panel.training.rounds_done() < round_number:
		await process_frame


func wait_for_training_to_end() -> void:
	while level.training_panel.is_training():
		await process_frame


func settings_of(neuron: PartView) -> Array:
	return range(4).map(func(dial: int) -> float: return board.board.setting_of(neuron.node_id, dial))


func saved_dials() -> Array:
	var saved := main.campaign.board(TRAINING)
	return range(4).map(
		func(dial: int) -> float: return saved.setting_of(saved.part_nodes()[0], dial)
	)


func everything_locked(neuron: PartView) -> Array:
	return [
		settings_of(neuron),
		neuron.position,
		board.parts.get_child_count(),
		wires_into(neuron),
		wires_into(output_view(0)),
	]


func drag_card(card: StepCard, to_place: int) -> void:
	var from := player.center(card)
	player.drag(from, from + Vector2(LoopTrack.left_of(to_place) - card.position.x, 0))


func loop_table() -> Array:
	return level.loop.rows.get_children().map(func(row: RoundRow) -> Array:
		var labels: Array[Label] = [row.heading]
		labels.append_array(row.results)
		if row.error:
			labels.append(row.error)
		return labels.map(func(label: Label) -> String: return label.text)
	)


func crowded_rows() -> Array:
	return level.loop.rows.get_children().filter(func(row: RoundRow) -> bool:
		var labels := row.get_children().filter(func(child: Node) -> bool: return child.text != "")
		var boxes := labels.map(text_box)
		for index in boxes.size():
			for other in index:
				if boxes[index].intersects(boxes[other]):
					return true
		return false
	).map(func(row: RoundRow) -> String: return row.heading.text)


func crowded_views() -> Array:
	return board.views.values().filter(has_overlapping_text).map(
		func(view: NodeView) -> String: return view.title
	)


func has_overlapping_text(view: NodeView) -> bool:
	var labels := view.get_children().filter(
		func(child: Node) -> bool: return child is Label and child.visible and child.text
	)
	var boxes := labels.map(text_box)
	for index in boxes.size():
		if not Rect2(Vector2.ZERO, view.size).encloses(boxes[index]):
			return true
		for other in index:
			if boxes[index].intersects(boxes[other]):
				return true
	return false


func gap_between_right_edges(first: Label, second: Label) -> float:
	var gap := absf(text_box(first).end.x - text_box(second).end.x)
	return 0.0 if gap < GAP_BETWEEN_FONTS else gap


func text_box(label: Label) -> Rect2:
	var box := label.get_character_bounds(0)
	for index in label.text.length():
		var bounds := label.get_character_bounds(index)
		if bounds.has_area():
			box = box.merge(bounds)
	var glyph_height := label.get_theme_font_size(&"font_size") * 0.75
	var spare := (label.get_line_height() - glyph_height) / 2
	box = box.grow_individual(0, -spare, 0, -spare)
	return Rect2(label.position + box.position, box.size)


func add_titled(title: String) -> PartView:
	var titles := titles_offered()
	return add_with_mouse(titles.find(title))


func wires_into(view: NodeView) -> Array:
	return view.input_ports.map(func(port: Port) -> Array: return [
		board.board.wire_source(port.node_id, port.slot),
		board.board.wire_source_slot(port.node_id, port.slot),
	])


func ends_inside() -> Array:
	return level.opened_board.outputs.get_children().map(
		func(view: NodeView) -> String: return view.value_labels[0].text
	)


func picture(title: String) -> void:
	expect_screen_reader_keeps_up(title)
	var folder := OS.get_environment(PICTURE_FOLDER)
	if not folder:
		return
	await process_frame
	await process_frame
	await RenderingServer.frame_post_draw
	var shown := Rect2i(main.get_global_rect())
	var path := folder.path_join("%s.png" % title)
	expect("%s is saved" % path, root.get_texture().get_image().get_region(shown).save_png(path), OK)


func expect_screen_reader_keeps_up(title: String) -> void:
	var controls := main.find_children("*", "Control", true, false)
	expect("%s: a screen reader is told when anything hides" % title, controls.filter(
		func(control: Control) -> bool:
			return not control.visibility_changed.is_connected(control.queue_accessibility_update)
	).size(), 0)
	expect("%s: no button is read twice" % title, controls.filter(
		func(control: Control) -> bool:
			return control is Button and control.text and control.accessibility_name.containsn(control.text)
	).map(func(button: Button) -> String: return button.accessibility_name), [])
	expect("%s: a screen reader can open what scrolls into view" % title, controls.filter(
		func(control: Control) -> bool:
			return control is ItemList or control is ScrollContainer and control is not ReadableScroll
	).map(path_in_game), [])
	expect("%s: a screen reader lists everything named" % title, controls.filter(
		func(control: Control) -> bool:
			var has_role := (
				control is Picture or control is Port or control is DialKnob or control is SymbolList
			)
			return control.get_class() == "Control" and control.accessibility_name and not has_role
	).map(path_in_game), [])
	expect("%s: a screen reader can use nothing that is locked" % title, controls.filter(
		func(control: Control) -> bool:
			return (
				control is BaseButton and control is not LockableButton
				or control is LineEdit and control is not NumberField
				or control is TextEdit and control is not CodeEditor
			)
	).map(path_in_game), [])
	expect("%s: a label is read by its name" % title, controls.filter(
		func(control: Control) -> bool:
			return control is Label and control.accessibility_name and control is not SpokenLabel
	).map(path_in_game), [])
	expect("%s: pointing on the board finds what is in view" % title, controls.filter(
		func(control: Control) -> bool:
			return is_read_on_board(control) and not control.is_transform_notification_enabled()
	).map(path_in_game), [])
	expect("%s: a screen reader's list goes on to its end" % title,
		controls.filter(ends_the_list_early).map(path_in_game), [])


func is_read_on_board(control: Control) -> bool:
	var is_read := (
		control is Label or control is BaseButton or control is LineEdit or control is Panel
		or control is Port or control is DialKnob
	)
	var above := control.get_parent()
	while is_read and above:
		if above is BoardScroll:
			return true
		above = above.get_parent()
	return false


func ends_the_list_early(control: Control) -> bool:
	var is_plain := control is BoxContainer or control is FlowContainer or control.get_class() == "Control"
	if not is_plain or control.accessibility_name or control.get_child_count(true) > 0:
		return false
	if not control.is_visible_in_tree():
		return false
	return [control.get_index(true) - 1, control.get_index(true) + 1].any(func(place: int) -> bool:
		if place < 0 or place >= control.get_parent().get_child_count(true):
			return false
		var beside := control.get_parent().get_child(place, true) as CanvasItem
		return beside != null and not beside.visible and beside.get_child_count(true) > 0
	)


func path_in_game(node: Node) -> String:
	return str(main.get_path_to(node))


func tilt(line: PackedVector2Array) -> float:
	return line[1].y - line[0].y


func check_mouse() -> void:
	await open_board()
	var part := add_with_mouse(0)
	await drag_wire(input_view(1), part.input_ports[0])
	await drag_wire(input_view(2), part.input_ports[1])
	await drag_wire(part, output_view(0).input_ports[0])
	expect("mouse wiring reaches the output at once", output_view(0).value_labels[0].text, "10")

	await drag_wire(input_view(0), part.input_ports[0])
	expect("a second wire replaces the first", output_view(0).value_labels[0].text, "6")

	await drag_wire(part, part.input_ports[0])
	expect("a loop is refused with a reason", board.status.text.contains("loop"), true)
	expect("a refused loop keeps the old wire", output_view(0).value_labels[0].text, "6")

	var before := part.position
	var grip := player.center(part)
	player.drag(grip, grip + Vector2(70, 45))
	expect("dragging moves a part", part.position, before + Vector2(70, 45))
	player.drag(player.center(part), Vector2(5000, 5000))
	expect("a part stays on the board", board.surface.get_global_rect().encloses(part.get_global_rect()), true)
	part.place(before)

	player.click(player.center(input_view(1).output_ports[0]))
	player.click(player.center(output_view(1).input_ports[0]))
	expect("clicking two dots connects them", output_view(1).value_labels[0].text, "5")
	await drag_wire(input_view(0), null)
	expect("a wire dropped on nothing is discarded", board.picked, null)

	var wire: WireLayer.Wire = board.wire_layer.wires.filter(
		func(candidate: WireLayer.Wire) -> bool: return candidate.target == output_view(1).input_ports[0]
	)[0]
	var middle := wire.path.sample_baked(wire.path.get_baked_length() / 2)
	player.click(board.field.get_global_transform() * middle)
	expect("clicking a wire removes it", output_view(1).value_labels[0].text, "–")

	player.click(player.center(part.remove_button))
	expect("the remove button removes the part", board.parts.get_child_count(), 0)
	expect("removing a part removes its wires", output_view(0).value_labels[0].text, "–")


func check_keyboard() -> void:
	await open_board()
	reach(board.toolbox.row_buttons[1])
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
	expect("keyboard wiring reaches the output", output_view(1).value_labels[0].text, "8")

	key_wire(input_view(2), part.input_ports[1])
	expect("keyboard wiring replaces a wire", output_view(1).value_labels[0].text, "5")
	expect("blame spreads to what it feeds", output_view(1).input_ports[0].is_blame, true)

	key_wire(part, part.input_ports[1])
	expect("a keyboard loop is refused with a reason", board.status.text.contains("loop"), true)

	reach(input_view(0).output_ports[0])
	player.press(KEY_ENTER)
	player.press(KEY_ESCAPE)
	expect("Escape lets go of a wire", board.picked, null)

	reach(output_view(1).input_ports[0])
	player.press(KEY_DELETE)
	expect("Delete removes a wire", output_view(1).value_labels[0].text, "–")

	reach(part)
	player.press(KEY_DELETE)
	expect("Delete removes a part", board.parts.get_child_count(), 0)


func check_solving() -> void:
	await open_board()
	player.click(player.center(level.run_button))
	expect("an unwired output is named", level.message.text.contains("“blame for a”"), true)

	var for_a := add_with_mouse(1)
	var for_b := add_with_mouse(0)
	await drag_wire(input_view(1), for_a.input_ports[0])
	await drag_wire(input_view(2), for_a.input_ports[1])
	await drag_wire(for_a, output_view(0).input_ports[0])
	await drag_wire(input_view(0), for_b.input_ports[0])
	await drag_wire(input_view(2), for_b.input_ports[1])
	await drag_wire(for_b, output_view(1).input_ports[0])
	expect("changing the wiring clears the last result", level.message.text, "")

	player.click(player.center(card(2)))
	expect("choosing a case puts it on the board", output_view(1).value_labels[0].text, "4.5")
	player.click(player.center(level.run_button))
	expect("a wrong part names the case and both values", level.message.text.begins_with(
		"Case 1: raising a by 1 changes the error by 10, but your board says 7."), true)
	expect("the failing case is on the board", output_view(0).value_labels[0].text, "7")
	expect("the failing case is marked in words", card(0).text.begins_with("Case 1: wrong"), true)
	expect("only the failing case is selected", card(0).button_pressed and not card(2).button_pressed, true)

	player.click(player.center(for_a.remove_button))
	reach(board.toolbox.row_buttons[0])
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
	await drag_wire(input_view(0), first.input_ports[0])
	await drag_wire(input_view(1), first.input_ports[1])
	await drag_wire(first, lucky.input_ports[0])
	await drag_wire(input_view(2), lucky.input_ports[1])
	await drag_wire(lucky, output_view(0).input_ports[0])
	await drag_wire(input_view(0), honest.input_ports[0])
	await drag_wire(input_view(2), honest.input_ports[1])
	await drag_wire(honest, output_view(1).input_ports[0])
	expect("the lucky wiring fits the visible case", output_view(0).value_labels[0].text, "10")

	for attempt in 2:
		player.click(player.center(level.run_button))
		await process_frame
		expect("one failing generated case joins the row", level.cases.get_child_count(), 2)
	expect("the visible case still passes", card(0).text.begins_with("Case 1: passed"), true)
	expect("the generated case is marked wrong", card(1).text.contains(": wrong"), true)
	expect("the generated case is on the board", card(1).button_pressed, true)
	expect(
		"the message gives the board's value for the generated case",
		level.message.text.contains("your board says %s." % output_view(0).value_labels[0].text),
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
	ScreenReader.use(level.hint_button, CLICK)
	expect("a screen reader can't ask for a fourth", level.hints.get_child_count(), openings.size())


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
	ScreenReader.use(main.map.cards[1], CLICK)
	expect("a screen reader can't open it either", main.level, null)

	await choose_level(0)
	expect("there is no way on before solving", level.next_button.visible, false)
	await solve_with_mouse()
	expect("solving names the new part", level.message.text.contains("Multiply × is now in your toolbox"), true)
	reach(level.next_button)
	player.press(KEY_ENTER)
	await enter_level()
	expect("the next level opens", level.title.text, "1.2 Second")
	expect("the unlocked part is offered", titles_offered().size(), 2)

	await resize_game(ROOMY_WINDOW)
	var part := add_with_mouse(1)
	await drag_wire(input_view(0), part.input_ports[0])
	await drag_wire(input_view(1), part.input_ports[1])
	await drag_wire(part, output_view(0).input_ports[0])
	var grip := player.center(part)
	player.drag(grip, grip + Vector2(250, 90))
	expect("dragging a part saves its place", main.campaign.places(1)[0], part.position)
	reach(part)
	player.press(KEY_RIGHT)
	var place := part.position

	await restart()
	expect("a sound save needs no notice", main.map.notice.visible, false)
	expect("a solved level stays solved", main.map.cards[0].text.contains("Solved"), true)
	expect("the toolbox is on the map", parts_on_map(), ["Multiply ×"])
	await picture("map")
	await choose_level(1)
	expect("wiring survives a restart", output_view(0).value_labels[0].text, "15")
	var restored: PartView = board.parts.get_child(0)
	await resize_game(Main.SMALLEST_WINDOW)
	expect("a smaller window leaves the part where it was put", restored.position, place)
	expect("the board grows wider than a small window", board.field.size.x > board.scroll.size.x, true)
	expect("the output stays beside the part", output_view(0).get_rect().intersects(restored.get_rect()), false)
	await scroll_to(restored)


func check_level_list() -> void:
	await start_game("res://levels", new_save_path())
	var map := main.map
	expect("a new game says what to play first", map.cards[0].text, "1.1 One dial\nPlay next")
	expect("only one level is next", cards_to_play_next(), [0])
	expect("Babbage sleeps until a chapter is finished", [map.portrait.figure.wakefulness,
		map.portrait.figure.knobs.size(), map.portrait.figure.accessibility_name], [0.0, 0, BabbageFigure.ASLEEP])
	expect("an empty toolbox is not shown", map.toolbox.visible, false)
	for extent: Vector2 in [Vector2(Main.SMALLEST_WINDOW), ROOMY_WINDOW, DESKTOP_WINDOW]:
		await resize_window(extent)
		expect("the level list fits a window of %s" % extent, main.size, extent)
		for grid: CardGrid in map.chapters.get_children().filter(
			func(shown: Control) -> bool: return shown is CardGrid
		):
			var columns := grid.column_count()
			var last_in_row: Control = grid.get_child(columns - 1)
			expect("a full row fills a window of %s" % extent,
				grid.size.x - last_in_row.get_rect().end.x < columns, true)
	await picture("level-list-new")
	ScreenReader.use(map.cards[0], CLICK)
	expect("a screen reader can open a level", main.level != null, true)


func check_resets() -> void:
	await open_two_levels()
	await choose_level(0)
	await solve_with_mouse()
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

	await solve_with_mouse()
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
	await solve_with_mouse()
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
	await solve_with_mouse()
	var file := FileAccess.open(main.save_path, FileAccess.WRITE)
	file.store_string("version = ")
	file.close()
	await restart()
	expect("a damaged save is reported", main.map.notice.is_visible_in_tree(), true)
	var kept := main.save_path.get_basename() + ".damaged-1.toml"
	expect("the notice says where the save went", main.map.notice.text.contains(kept), true)
	expect("the damaged save is kept", FileAccess.get_file_as_string(kept), "version = ")


func check_sounds() -> void:
	await open_two_levels()
	await choose_level(0)
	var part := add_with_mouse(0)
	expect("adding a part is silent", sounds_heard(), [])
	await drag_wire(input_view(1), part.input_ports[0])
	expect("connecting has a sound", sounds_heard(), [Sounds.Effect.CONNECTED])
	key_wire(input_view(2), part.input_ports[1])
	expect("connecting by keyboard sounds the same", sounds_heard(), [Sounds.Effect.CONNECTED])
	await drag_wire(part, part.input_ports[0])
	expect("a refused wire has its own sound and a reason", [sounds_heard(), board.status.text.contains("loop")],
		[[Sounds.Effect.REFUSED], true])
	player.click(player.center(level.run_button))
	expect("failing has its own sound and a message", [sounds_heard(), level.message.text.is_empty()],
		[[Sounds.Effect.FAILED], false])
	player.click(player.center(part.remove_button))
	await solve_with_mouse()
	sounds_heard()
	player.click(player.center(level.run_button))
	expect("passing has its own sound", sounds_heard(), [Sounds.Effect.PASSED])
	main.sounds.say_letter(",".unicode_at(0))
	expect("a comma between names is a pause", main.sounds.voice.playing, false)
	main.sounds.say_letter("a".unicode_at(0))
	expect("a letter can be heard", main.sounds.voice.playing, true)
	var recordings := {}
	for stream: AudioStreamWAV in Sounds.effects.values() + Sounds.letters:
		expect("a sound lasts less than a second", stream.get_length() < 1, true)
		expect("a sound starts and ends quietly", [stream.data.decode_s16(0), stream.data.decode_s16(
			stream.data.size() - Tone.BYTES_PER_SAMPLE)], [0, 0])
		recordings[stream.data] = true
	expect("every effect and vowel differs", recordings.size() >= Sounds.effects.size() + Sounds.VOWELS.size(), true)


func check_volume() -> void:
	await open_two_levels()
	var volume := main.map.volume
	expect("the sound starts on", [volume.reading.text, volume.mute_button.text, AudioServer.is_bus_mute(0)],
		["70%", "Mute", false])
	var usual := AudioServer.get_bus_volume_linear(0)
	var from := grabber_of(volume.slider)
	var middle := volume.slider.get_global_rect().get_center()
	player.move_mouse(from)
	player.set_button(from, true)
	player.move_mouse(middle, true)
	expect("dragging changes the volume at once", [volume.reading.text, AudioServer.get_bus_volume_linear(0) < usual,
		sounds_heard()], ["50%", true, []])
	player.set_button(middle, false)
	expect("letting go lets the player hear it", sounds_heard(), [Sounds.Effect.CONNECTED])
	player.turn_wheel(middle, MOUSE_BUTTON_WHEEL_DOWN)
	expect("the wheel leaves the volume alone", volume.reading.text, "50%")
	reach(volume.slider)
	player.press(KEY_LEFT)
	expect("an arrow key changes it a little", [volume.reading.text, sounds_heard()],
		["45%", [Sounds.Effect.CONNECTED]])
	reach(volume.mute_button)
	await picture("volume")
	player.press(KEY_ENTER)
	expect("the sound can be muted by keyboard", [volume.reading.text, volume.mute_button.text,
		AudioServer.is_bus_mute(0)], ["Muted", "Unmute", true])
	await resize_window(Main.SMALLEST_WINDOW)
	expect("the volume fits the smallest window", main.get_global_rect().encloses(volume.get_global_rect()), true)
	await picture("volume-muted")

	main.map.reset_everything()
	await restart()
	volume = main.map.volume
	expect("a restart and a full reset keep it muted", [volume.reading.text, volume.slider.value,
		AudioServer.is_bus_mute(0)], ["Muted", 45.0, true])
	player.click(player.center(volume.mute_button))
	expect("unmuting brings the volume back", [volume.reading.text, AudioServer.is_bus_mute(0)], ["45%", false])
	player.click(player.center(volume.mute_button))
	reach(volume.slider)
	player.press(KEY_RIGHT)
	expect("turning the volume unmutes it", [volume.reading.text, AudioServer.is_bus_mute(0)], ["50%", false])


func check_sound_settings() -> void:
	var path := main.sounds.settings.path
	var saved := FileAccess.get_file_as_string(path)
	expect("the settings are beside the save", path.get_base_dir(), main.save_path.get_base_dir())
	for damaged: String in ["", saved.left(-3), "[]", '{"volume": "loud", "is_muted": 1}']:
		var file := FileAccess.open(path, FileAccess.WRITE)
		file.store_string(damaged)
		file.close()
		await restart()
		expect("damaged settings %s give the usual volume" % damaged, main.map.volume.reading.text, "70%")
	DirAccess.remove_absolute(path)
	DirAccess.make_dir_absolute(path)
	player.click(player.center(main.map.volume.mute_button))
	expect("settings that can't be saved are reported", main.map.notice.text, SoundSettings.COULD_NOT_BE_SAVED)
	DirAccess.remove_absolute(path)
	player.click(player.center(main.map.volume.mute_button))
	expect("the report goes once they can", main.map.notice.visible, false)


func sounds_heard() -> Array:
	var heard := []
	for effect in main.sounds.players:
		if main.sounds.players[effect].playing:
			heard.append(effect)
			main.sounds.players[effect].stop()
	return heard


func check_letters() -> void:
	await start_game(write_levels(levels_with_letters()), new_save_path())
	await choose_level(0)
	expect("letters open first", level.title.text, "3.1 Letters in")
	expect("a case shows its letter and its number", card(0).text, "Case 1\nletter\u00a0b (2)\nneeded [0, 0, 1]\nlist –")
	expect("a case shows the end mark", card(1).text.get_slice("\n", 1), "letter\u00a0end (0)")
	expect("the board shows the letter", input_view(0).value_labels[0].text, "b (2)")
	expect("there is no list to read yet", level.list_reader.visible, false)

	var matches: Array[PartView] = [add_titled("Match"), add_titled("Match"), add_titled("Match")]
	var bundle := add_titled("Bundle")
	expect("a list can be read as soon as there is one", [level.list_reader.visible, places_read()],
		[true, ["end –", "a –", "b –"]])
	for slot in 3:
		await drag_wire(input_view(0), matches[slot].input_ports[0])
		await drag_wire(matches[slot], bundle.input_ports[slot])
	await drag_wire(bundle, output_view(0).input_ports[0])
	expect("three Matches and a Bundle fit side by side", overlapping_parts(), 0)
	player.click(player.center(level.run_button))
	expect("no place at 1 is explained", level.message.text.contains("No place is 1"), true)
	player.click(player.center(card(1)))
	expect("several places at 1 are on the board", output_view(0).value_labels[0].text, "[1, 1, 1]")
	type_dials(matches[1], ["2"])
	type_dials(matches[2], ["1"])
	player.click(player.center(level.run_button))
	expect("the wrong place is explained", level.message.text.contains("The 1 is in the place for “a”"), true)
	await picture("letters-wrong-place")
	type_dials(matches[1], ["1"])
	type_dials(matches[2], ["2"])
	player.click(player.center(level.run_button))
	expect("three Matches solve it", main.campaign.is_solved(0), true)
	expect("Letter input joins the toolbox", level.message.text.ends_with("Letter input is now in your toolbox."), true)
	player.click(player.center(card(2)))
	expect("the list is read with its letters", places_read(), ["end 0", "a 1", "b 0"])
	expect("no text overlaps", crowded_views(), [])
	await picture("letters-solved")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("letters fit the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("every place fits in the smallest window", places_cut_off(), [])
	await picture("letters-smallest")


func check_letter_input() -> void:
	await resize_window(ROOMY_WINDOW)
	player.click(player.center(level.next_button))
	await enter_level()
	var part: BuiltView = add_titled("Letter input")
	await drag_wire(input_view(0), part.input_ports[0])
	await drag_wire(part, output_view(0).input_ports[0])
	expect("a long list is summed up", [part.value_labels[0].text, output_view(0).value_labels[0].text],
		["q 1, rest 0", "q 1, rest 0"])
	expect("a screen reader hears the sum", part.accessibility_name, "Letter input, q 1, rest 0")
	expect("only the wire with the list says how long it is", list_lengths(), [27, 0])
	expect("a card sums it up too", card(0).text.ends_with("needed q 1, rest 0\nlist q 1, rest 0"), true)
	expect("no text overlaps with long lists", crowded_views(), [])
	var texts := places_read()
	expect("every place is there", [texts.size(), texts[0], texts[17], texts[26]], [27, "end 0", "q 1", "z 0"])
	await picture("letter-input")
	player.click(player.center(part.open_button))
	expect("Letter input opens to the small wiring", [level.inside_caption.text.begins_with(
		"Your wiring from 3.1, with the letter from its case 1."), ends_inside()], [true, ["[0, 0, 1]"]])
	expect("the reader follows the opened wiring", places_read(), ["end 0", "a 0", "b 1"])
	await picture("letter-input-opened")
	player.click(player.center(level.close_button))
	expect("closing brings the long list back", places_read().size(), 27)


func check_reading_by_keyboard() -> void:
	var reader := level.list_reader
	var scale: PartView = add_titled("Multiply ×")
	var sum: PartView = add_titled("Add +")
	var part: PartView = board.parts.get_child(0)
	await drag_wire(part, scale.input_ports[0])
	await drag_wire(part, scale.input_ports[1])
	await drag_wire(part, sum.input_ports[0])
	await drag_wire(scale, sum.input_ports[1])
	reach(sum)
	expect("focusing a part reads its list", [reader.heading.text, places_read()[17]], ["Place by place: Add +", "q 2"])
	player.click(output_view(0).get_global_rect().position + Vector2(40, 12))
	expect("choosing an end reads its list", [reader.heading.text, places_read()[17]], ["Place by place: list", "q 1"])
	reach(sum.input_ports[1])
	expect("choosing an input dot reads what arrives", reader.heading.text, "Place by place: Multiply ×")
	reach(reader.places)
	for place in 6:
		player.press(KEY_RIGHT)
	expect("the Right key goes on to the next row", reader.places.marked, 5)
	for place in 2:
		player.press(KEY_LEFT)
	expect("the Left key goes back to the row before", reader.places.marked, 3)
	expect("the arrow keys stay in the list", root.gui_get_focus_owner(), reader.places)
	player.type("q")
	expect("a letter key jumps to its place", reader.places.marked, 17)
	var visited := []
	for key: Key in [KEY_DOWN, KEY_UP, KEY_PAGEUP, KEY_PAGEDOWN, KEY_E, KEY_E, KEY_Q]:
		if key in [KEY_E, KEY_Q]:
			player.type(OS.get_keycode_string(key).to_lower())
		else:
			player.press(key)
		visited.append(reader.places.marked)
	expect("the other keys move by rows and through the letters", visited, [21, 17, 1, 17, 0, 5, 17])
	await resize_game(Main.SMALLEST_WINDOW)
	expect("27 places fit the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("no place is cut off", places_cut_off(), [])
	await picture("letter-input-smallest")
	reach(card(1))
	player.press(KEY_ENTER)
	expect("another case is read right away", [places_read()[0], places_read()[17]], ["end 1", "q 0"])
	expect("the chosen place stays chosen", reader.places.marked, 17)


func check_counts() -> void:
	await start_game(write_levels(levels_with_counts()), new_save_path())
	await choose_level(0)
	expect("a case needs a list of chances", card(0).text,
		"Case 1\nletter\u00a0q (17)\nneeded most u 0.97\nchances –")
	var tally := add_titled("Tally")
	await drag_wire(input_view(0), tally.input_ports[0])
	await drag_wire(tally, output_view(0).input_ports[0])
	expect("Tally sends out the counts from the names", [tally.value_labels[0].text, places_read()[U]],
		["most u 57", "u 57"])
	player.click(player.center(level.run_button))
	expect("counts left as they are are explained", level.message.text.contains("these are still the counts after “q”"), true)

	var divide := add_titled("Divide ÷")
	var dial := add_titled("Dial")
	expect("both inputs of Divide are named", divide.input_ports.map(
		func(port: Port) -> String: return port.accessibility_name.get_slice(" input of", 0)),
		["amount", "divided by"])
	await drag_wire(tally, divide.input_ports[1])
	expect("a list can't be what Divide divides by", board.status.text,
		"Divide ÷ takes a single number, but it would get a list of 27.")
	await drag_wire(tally, divide.input_ports[0])
	await drag_wire(dial, divide.input_ports[1])
	await drag_wire(divide, output_view(0).input_ports[0])
	player.click(player.center(level.run_button))
	expect("dividing by 0 is explained", level.message.text.contains("your board divides by 0 here"), true)
	await picture("counts-divided-by-0")
	type_dials(dial, ["10"])
	player.click(player.center(level.run_button))
	expect("the wrong total is explained", level.message.text.contains("Every count was divided by 10"), true)
	await picture("counts-wrong-total")

	player.click(player.center(dial.remove_button))
	var total := add_titled("Total")
	await drag_wire(tally, total.input_ports[0])
	await drag_wire(total, divide.input_ports[1])
	expect("Tally, Total, and Divide fit side by side", overlapping_parts(), 0)
	player.click(player.center(level.run_button))
	expect("dividing by the total solves it", main.campaign.is_solved(0), true)
	expect("Divide and Count table join the toolbox", level.message.text.ends_with(
		"Divide ÷ is now in your toolbox. Count table is now in your toolbox."), true)
	player.click(output_view(0).get_global_rect().position + Vector2(40, 12))
	expect("the chances are read with their letters", places_read()[U], "u 0.97")
	expect("no text overlaps", crowded_views(), [])
	await picture("counts-solved")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("counts fit the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	await expect_places_to_fit_in_every_case()
	await picture("counts-smallest")


func check_count_table() -> void:
	await resize_window(ROOMY_WINDOW)
	player.click(player.center(level.next_button))
	await enter_level()
	var part: BuiltView = add_titled("Count table")
	await drag_wire(input_view(0), part.input_ports[0])
	await drag_wire(part, output_view(0).input_ports[0])
	expect("the Count table gives the same chances", card(0).text.ends_with(
		"needed most u 0.97\nchances most u 0.97"), true)
	player.click(player.center(level.run_button))
	expect("the Count table solves its own level", main.campaign.is_solved(1), true)
	expect("no text overlaps on the Count table", crowded_views(), [])
	player.click(player.center(part.open_button))
	var letter: NodeView = level.opened_board.inputs.get_child(0)
	expect("it opens with the letter that reaches it", [letter.value_labels[0].text, ends_inside()],
		["q (17)", ["most u 0.97"]])
	await picture("count-table-opened")
	player.click(player.center(level.close_button))


func check_probability_challenge() -> void:
	await start_game(write_levels(levels_with_chance_challenges()), new_save_path())
	expect("chapter 3 has two challenges", [main.map.cards[0].text, main.map.cards[3].text], [
		"Skip challenge: Probability and sampling\nOptional: skips 3.2 and 3.3",
		"Skip challenge: Surprise and entropy\nLocked: solve 3.3 first",
	])
	await picture("chance-challenges-map")
	await choose_level(0)
	expect("the challenge gives counts", card(0).text, "Case 1\ncounts after “q”\nmost u 57\npicks –")
	expect("the counts are read letter by letter", [level.list_reader.heading.text, places_read()[U]],
		["Place by place: counts after “q”", "u 57"])
	expect("resetting the challenge says what goes", level.reset.warning_label.text,
		LevelView.CODE_CHALLENGE_RESET_WARNING)
	await picture("probability-challenge-start")
	await run_code()
	expect("a count is never below a roll", level.message.text.contains("so even a single count is above it"), true)
	await write_code(RIGHT_PICKER)
	await run_code()
	expect("a picker for chances isn't enough", main.campaign.is_solved(0), false)
	await write_code(PICKER_FROM_COUNTS)
	await run_code()
	expect("the challenge gives the parts of both levels", level.message.text.ends_with(
		"Divide ÷ is now in your toolbox. Count table is now in your toolbox. Picker is now in your toolbox."), true)
	player.click(player.center(card(2)))
	await process_frame
	expect("counts and picks are read together", [level.list_reader.heading.text, places_read()[0]],
		["Count and picks after “a”", "end 1674, 26×"])
	expect("no count is cut off", places_cut_off(), [])
	await picture("probability-challenge-solved")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the challenge fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("no count is cut off in the smallest window", places_cut_off(), [])
	await picture("probability-challenge-smallest")
	await resize_window(ROOMY_WINDOW)
	player.click(player.center(level.map_button))
	await process_frame
	await process_frame
	expect("the levels it skips stay playable", main.map.cards.slice(0, 5).map(
		func(shown: LevelCard) -> String: return shown.text.get_slice("\n", 1)
	), ["Passed", "Skipped, ready to play", "Skipped, ready to play", "Optional: skips 3.4 and 3.5", "Play next"])
	await choose_level(2)
	expect("a skipped code level warns about code", level.reset.warning_label.text,
		LevelView.SKIPPED_CODE_RESET_WARNING)
	level.leave()
	await process_frame


func check_surprise_challenge() -> void:
	await choose_level(3)
	expect("the challenge supplies Log", [level.title.text, titles_offered().has("Log"), titles_offered().has("Surprise")],
		["Skip challenge: Surprise and entropy", true, false])
	var log_part := add_titled("Log")
	var dot := add_titled("Dot")
	await drag_wire(input_view(0), log_part.input_ports[0])
	await drag_wire(input_view(0), dot.input_ports[0])
	await drag_wire(log_part, dot.input_ports[1])
	await drag_wire(dot, output_view(0).input_ports[0])
	player.click(player.center(level.run_button))
	expect("a forgotten sign is explained in the challenge", level.message.text.ends_with(
		"so its sign has to be turned around."), true)
	var dial := add_titled("Dial")
	var product := add_titled("Multiply ×")
	await drag_wire(dot, product.input_ports[0])
	await drag_wire(dial, product.input_ports[1])
	await drag_wire(product, output_view(0).input_ports[0])
	type_dials(dial, ["-1"])
	expect("the four parts fit side by side", overlapping_parts(), 0)
	expect("a chance of 0 leaves no unusable number", unusable_numbers(board), [])
	player.click(player.center(level.run_button))
	expect("the challenge gives both parts", level.message.text.ends_with(
		"Surprise is now in your toolbox. Entropy meter is now in your toolbox."), true)
	expect("no text overlaps", crowded_views(), [])
	await picture("surprise-challenge-solved")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the surprise challenge fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	await picture("surprise-challenge-smallest")
	await resize_window(ROOMY_WINDOW)
	player.click(player.center(level.next_button))
	await enter_level()
	expect("the challenge leads to 3.6", [level.title.text, titles_offered().slice(-3)],
		["3.6 Scores to chances", ["Count table", "Surprise", "Entropy meter"]])


func titles_offered() -> Array:
	return board.toolbox.row_buttons.map(func(button: Button) -> String: return button.text)


func check_surprise() -> void:
	await start_game(write_levels(levels_with_surprise()), new_save_path())
	await choose_level(0)
	expect("a chance is turned into a surprise", [level.title.text, card(1).text],
		["3.4 Surprise", "Case 2\nchance\u00a00.5\nneeded 0.69\nsurprise –"])
	var log_part := add_titled("Log")
	await drag_wire(input_view(0), log_part.input_ports[0])
	await drag_wire(log_part, output_view(0).input_ports[0])
	player.click(player.center(level.run_button))
	expect("a forgotten minus sign is explained", level.message.text.ends_with(
		"so its sign has to be turned around."), true)
	await picture("surprise-without-minus")

	var dial := add_titled("Dial")
	var product := add_titled("Multiply ×")
	await drag_wire(log_part, product.input_ports[0])
	await drag_wire(dial, product.input_ports[1])
	await drag_wire(product, output_view(0).input_ports[0])
	expect("a dial at 0 leaves no unusable number", unusable_numbers(board), [])
	type_dials(dial, ["-1"])
	expect("Log, Dial, and Multiply fit side by side", overlapping_parts(), 0)
	player.click(player.center(level.run_button))
	expect("turning the sign around solves it", main.campaign.is_solved(0), true)
	expect("Surprise joins the toolbox", level.message.text.ends_with("Surprise is now in your toolbox."), true)
	expect("no text overlaps", crowded_views(), [])
	await picture("surprise-solved")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("surprise fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	await picture("surprise-smallest")


func check_entropy() -> void:
	await resize_window(ROOMY_WINDOW)
	player.click(player.center(level.next_button))
	await enter_level()
	expect("a case says which letter its chances come after", card(0).text,
		"Case 1\nchances\u00a0after “q”\nneeded 0.17\naverage surprise –")
	var surprise: BuiltView = add_titled("Surprise")
	var total := add_titled("Total")
	await drag_wire(input_view(0), surprise.input_ports[0])
	await drag_wire(surprise, total.input_ports[0])
	await drag_wire(total, output_view(0).input_ports[0])
	reach(surprise)
	expect("every surprise can be read, even for a chance of 0", [places_read()[1], places_read()[U]],
		["a 100", "u 0.03"])
	player.click(player.center(level.run_button))
	expect("counting every symbol equally is explained", level.message.text.contains(
		"That counts the surprise of every symbol equally"), true)
	await picture("entropy-counted-equally")

	player.click(player.center(total.remove_button))
	var dot := add_titled("Dot")
	await drag_wire(input_view(0), dot.input_ports[0])
	await drag_wire(surprise, dot.input_ports[1])
	await drag_wire(dot, output_view(0).input_ports[0])
	expect("Surprise and Dot fit side by side", overlapping_parts(), 0)
	for index in level.cases.get_child_count():
		player.click(player.center(card(index)))
		expect("a chance of 0 leaves no unusable number in case %d" % (index + 1), unusable_numbers(board), [])
	player.click(player.center(level.run_button))
	expect("weighing by the chances solves it", main.campaign.is_solved(1), true)
	expect("the best possible score is shown", level.message.text.contains(
		"the average surprise comes to 2.3939. That is the best possible score"), true)
	expect("Entropy meter joins the toolbox", level.message.text.ends_with(
		"Entropy meter is now in your toolbox."), true)
	expect("no text overlaps on the average", crowded_views(), [])
	await picture("entropy-solved")
	player.click(player.center(card(1)))
	player.click(player.center(surprise.open_button))
	expect("Surprise opens with the highest chance", level.inside_caption.text.ends_with(
		"This is the place with the highest chance."), true)
	expect("the opened wiring has no unusable number", unusable_numbers(level.opened_board), [])
	await picture("surprise-opened")
	player.click(player.center(level.close_button))
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the average fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("no place is cut off", places_cut_off(), [])
	await picture("entropy-smallest")


func check_softmax() -> void:
	await start_game(write_levels(levels_with_scores()), new_save_path())
	await choose_level(0)
	expect("scores need chances", [level.title.text, card(0).text], ["3.6 Scores to chances",
		"Case 1\nscores\u00a0[1, −1, 2]\nneeded [0.26, 0.04, 0.71]\nchances –"])
	var total := add_titled("Total")
	var divide := add_titled("Divide ÷")
	await drag_wire(input_view(0), total.input_ports[0])
	await drag_wire(input_view(0), divide.input_ports[0])
	await drag_wire(total, divide.input_ports[1])
	await drag_wire(divide, output_view(0).input_ports[0])
	player.click(player.center(level.run_button))
	expect("sharing out the scores themselves is explained", level.message.text.contains(
		"dividing leaves it below 0. First turn every score into a number above 0."), true)
	expect("the case with a score below 0 is on the board", input_view(0).value_labels[0].text, "[1, −1, 2]")
	await picture("softmax-without-exp")

	var exp_part := add_titled("Exp")
	await drag_wire(input_view(0), exp_part.input_ports[0])
	await drag_wire(exp_part, total.input_ports[0])
	await drag_wire(exp_part, divide.input_ports[0])
	expect("Exp, Total, and Divide fit side by side", overlapping_parts(), 0)
	player.click(player.center(level.run_button))
	expect("Exp solves it", main.campaign.is_solved(0), true)
	expect("Softmax joins the toolbox", level.message.text.ends_with("Softmax is now in your toolbox."), true)
	expect("no text overlaps on Softmax", crowded_views(), [])
	await picture("softmax-solved")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("Softmax fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	await picture("softmax-smallest")


func check_letter_error() -> void:
	await resize_window(ROOMY_WINDOW)
	player.click(player.center(level.next_button))
	await enter_level()
	expect("a case gives chances and the next letter", card(0).text,
		"Case 1\nchances\u00a0after “q”, next letter\u00a0u (21)\nneeded 0.03\nerror –")
	var truth := add_titled("Letter input")
	var dot := add_titled("Dot")
	await drag_wire(input_view(1), truth.input_ports[0])
	await drag_wire(input_view(0), dot.input_ports[0])
	await drag_wire(truth, dot.input_ports[1])
	await drag_wire(dot, output_view(0).input_ports[0])
	player.click(player.center(level.run_button))
	expect("the chance itself is no error", level.message.text.contains(
		"It goes up when the guess gets better, but an error has to go down."), true)
	await picture("letter-error-chance")
	var surprise := add_titled("Surprise")
	await drag_wire(input_view(0), surprise.input_ports[0])
	await drag_wire(surprise, dot.input_ports[0])
	expect("Letter input, Dot, and Surprise fit side by side", overlapping_parts(), 0)
	player.click(player.center(level.run_button))
	expect("the surprise of the right letter solves it", main.campaign.is_solved(1), true)
	expect("Letter error joins the toolbox", level.message.text.ends_with(
		"Letter error is now in your toolbox."), true)
	expect("no text overlaps on the letter error", crowded_views(), [])
	await picture("letter-error-solved")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the letter error fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("no place is cut off", places_cut_off(), [])
	await picture("letter-error-smallest")


func check_score_blame() -> void:
	await resize_window(ROOMY_WINDOW)
	player.click(player.center(level.next_button))
	await enter_level()
	expect("a case gives scores and the next letter", card(0).text,
		"Case 1\nscores\u00a0after “q”, next letter\u00a0u (21)")
	var softmax: BuiltView = add_titled("Softmax")
	var truth := add_titled("Letter input")
	var subtract := add_titled("Subtract −")
	expect("both inputs of Subtract are named", subtract.input_ports.map(
		func(port: Port) -> String: return port.accessibility_name.get_slice(" input of", 0)),
		["amount", "take away"])
	await drag_wire(input_view(0), softmax.input_ports[0])
	await drag_wire(input_view(1), truth.input_ports[0])
	await drag_wire(truth, subtract.input_ports[0])
	await drag_wire(softmax, subtract.input_ports[1])
	await drag_wire(subtract, output_view(0).input_ports[0])
	player.click(player.center(level.run_button))
	expect("truth minus chances points the wrong way", level.message.text.contains(
		"your blame points the wrong way for every score"), true)
	await picture("score-blame-wrong-way")
	await drag_wire(softmax, subtract.input_ports[0])
	await drag_wire(truth, subtract.input_ports[1])
	expect("Softmax, Letter input, and Subtract fit side by side", overlapping_parts(), 0)
	player.click(player.center(level.run_button))
	expect("chances minus truth solves it", main.campaign.is_solved(2), true)
	expect("both parts join the toolbox", level.message.text.ends_with(
		"Subtract − is now in your toolbox. Letter error, backward is now in your toolbox."), true)
	expect("a list of blame names its lowest and highest", output_view(0).value_labels[0].text,
		"u\u00a0−0.33 to end\u00a00.02")
	player.click(output_view(0).get_global_rect().position + Vector2(40, 12))
	expect("the blame is read letter by letter", [places_read()[0], places_read()[U]], ["end 0.02", "u −0.33"])
	expect("no text overlaps on the blame", crowded_views(), [])
	await picture("score-blame-solved")
	player.click(player.center(softmax.open_button))
	expect("Softmax opens with all 27 scores", [level.inside_caption.text, ends_inside(), places_read().size()],
		["Your wiring from 3.6, with the numbers reaching this part now.", ["most u 0.67"], 27])
	await picture("softmax-opened")
	player.click(player.center(level.close_button))
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the blame fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("no place is cut off", places_cut_off(), [])
	await picture("score-blame-smallest")


func check_reusing_letter_error() -> void:
	await resize_window(DESKTOP_WINDOW)
	player.click(player.center(level.next_button))
	await enter_level()
	var softmax := add_titled("Softmax")
	var letter_error: BuiltView = add_titled("Letter error")
	var backward: BuiltView = add_titled("Letter error, backward")
	await drag_wire(input_view(0), softmax.input_ports[0])
	await drag_wire(softmax, letter_error.input_ports[0])
	await drag_wire(input_view(1), letter_error.input_ports[1])
	await drag_wire(input_view(0), backward.input_ports[0])
	await drag_wire(input_view(1), backward.input_ports[1])
	await drag_wire(backward, output_view(0).input_ports[0])
	expect("the parts of chapter 3 fit side by side", overlapping_parts(), 0)
	expect("no text overlaps on the parts of chapter 3", crowded_views(), [])
	expect("only the backward part sends blame", [
		board.board.carries_blame(letter_error.node_id), board.board.carries_blame(backward.node_id)
	], [false, true])
	player.click(player.center(level.run_button))
	expect("the part solves its own level", main.campaign.is_solved(3), true)
	reach(backward)
	var title_end := text_box(backward.title_label).end.x
	expect("its title ends before the Open button", title_end < backward.open_button.position.x - 6, true)
	expect("the heading of its list fits", [level.list_reader.heading.text, text_box(level.list_reader.heading).size.x
		< level.list_reader.size.x], ["Place by place: Letter error, backward", true])
	await picture("letter-error-backward")
	player.click(player.center(letter_error.open_button))
	expect("Letter error opens with the numbers that reach it", [level.inside_caption.text, ends_inside()],
		["Your wiring from 3.7, with the numbers reaching this part now.", ["0.39"]])
	await picture("letter-error-opened")
	player.click(player.center(level.close_button))
	player.click(player.center(backward.open_button))
	expect("Letter error, backward opens too", [level.inside_caption.text, ends_inside()],
		["Your wiring from 3.8, with the numbers reaching this part now.", ["u\u00a0−0.33 to end\u00a00.02"]])
	await picture("letter-error-backward-opened")
	player.click(player.center(level.close_button))


func check_learning_to_count() -> void:
	await open_letter_training()
	var panel := level.training_panel
	expect("the score to reach is the count table's", [level.title.text, level.average_error.text,
		level.error_goal.text], ["3.9 It learned to count", "Average error –",
		"The count table’s is 2.3939, the best possible"])
	expect("no letter has a gap before there is a machine", gaps_shown()[0], "end –")
	player.click(player.center(level.run_button))
	expect("an unwired machine is not trained", level.message.text, "Nothing is reaching “chances” yet.")
	var table := add_titled("Count table")
	await drag_wire(input_view(0), table.input_ports[0])
	await drag_wire(table, output_view(0).input_ports[0])
	player.click(player.center(level.run_button))
	expect("looking the counts up is refused with a reason", [
		level.message.text.begins_with("Your machine looks the counts up"), board.is_locked
	], [true, false])
	player.click(player.center(table.remove_button))
	var parts := await wire_letter_model()
	expect("the parts fit side by side", overlapping_parts(), 0)
	expect("no text overlaps on the letter model", crowded_views(), [])
	expect("at first every symbol gets the same chance", [level.average_error.text, gaps_shown()[Q]],
		["Average error 3.2958", "q 0.93"])
	await picture("counting-untrained")

	player.click(player.center(level.run_button))
	await wait_for_training_to_end()
	expect("a small step size crawls", [level.message.text.begins_with(
		"In 1000 rounds the average error went from 3.2958 to 2.6363. The count table’s is 2.3939."),
		level.message.text.ends_with("with more rounds or a bigger step size.")], [true, true])
	type_into(panel.step_size, "50")
	var error_before := shown_error()
	player.click(player.center(level.run_button))
	await wait_for_training_to_end()
	expect("a step size that is too big runs away", level.message.text.begins_with("The error ran away to "), true)
	expect("the best dials so far are back on the board", shown_error() <= error_before, true)
	await picture("counting-ran-away")

	type_into(panel.step_size, "5")
	type_into(panel.rounds, "20000")
	var picture_before: PackedByteArray = parts[1].picture.shades
	player.click(player.center(level.run_button))
	var errors: Array[float] = []
	var frames := 0
	while panel.is_training():
		errors.append(shown_error())
		if frames == 3:
			await picture("counting")
		frames += 1
		await process_frame
	expect("training spans many frames", frames > 20, true)
	var falling := errors.duplicate()
	falling.sort()
	falling.reverse()
	expect("the error is seen falling", [errors == falling, errors[0] > errors[-1]], [true, true])
	expect("the picture of the dials changes", parts[1].picture.shades == picture_before, false)
	expect("the chances match the counts", [main.campaign.is_solved(LETTER_MODEL), level.message.text.contains(
		"Every chance is now within 0.01 of your count table."), level.message.text.ends_with(
		"Letter model is now in your toolbox.")], [true, true, true])
	expect("the error ends close to the count table's", level.average_error.text, "Average error 2.3948")
	expect("the plot covers the whole run", [panel.plot.errors[-1].x, panel.plot.rounds], [20000.0, 20000])
	await picture("counting-solved")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the level fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	expect("the result reads across the page", level.message.get_line_count() < 6, true)
	expect("no place is cut off", places_cut_off(), [])
	expect("no gap is cut off", texts_cut_off(level.gaps.letters), [])
	expect("the level text keeps its room", level.brief.size.y > 200, true)
	for shown: Control in [panel.step_size, panel.rounds, panel.progress, level.list_reader]:
		expect("the settings and the list fit beside the board",
			main.get_global_rect().encloses(shown.get_global_rect()), true)
	expect("the plot has room", panel.plot.size.y >= 160.0 and panel.plot.size.x >= 200.0, true)
	await picture("counting-smallest")
	level.work.scroll_vertical = 10000
	await picture("counting-smallest-below")
	await resize_window(DESKTOP_WINDOW)
	await picture("counting-desktop")


func check_comparing_letters() -> void:
	await resize_window(ROOMY_WINDOW)
	var letters := level.gaps.letters
	expect("the first case is the chosen letter", letters.marked, Q)
	expect("learned and counted chances are side by side", [level.list_reader.heading.text, places_read()[U]],
		["Learned, counted after “q”", "u 0.96, 0.97"])
	reach(letters)
	player.type("a")
	expect("typing a letter chooses it", input_view(0).value_labels[0].text, "a (1)")
	player.press(KEY_LEFT)
	await process_frame
	expect("the end mark can be chosen by keyboard", [letters.marked, input_view(0).value_labels[0].text,
		level.list_reader.heading.text], [0, "end (0)", "Learned, counted after the end mark"])
	expect("the heading fits", text_box(level.list_reader.heading).size.x < level.list_reader.size.x, true)
	expect("a pair is never cut off", places_cut_off(), [])
	player.press(KEY_RIGHT)
	expect("the next letter follows", input_view(0).value_labels[0].text, "a (1)")
	player.click(board.parts.get_child(1).global_position + Vector2(60, 12))
	expect("the scores can still be read", level.list_reader.heading.text, "Place by place: Letter layer")
	var x_box := letters.box_of(X)
	player.click(letters.global_position + x_box.get_center())
	expect("choosing a letter goes back to comparing", [level.list_reader.heading.text, input_view(0).value_labels[0].text],
		["Learned, counted after “x”", "x (24)"])
	ScreenReader.use(letters, CLICK, Q)
	expect("a letter pressed through a screen reader is shown", [letters.marked,
		level.list_reader.heading.text, input_view(0).value_labels[0].text], [Q, "Learned, counted after “q”", "q (17)"])
	reach(level.run_button)
	ScreenReader.use(letters, FOCUS, X)
	expect("a letter reached through a screen reader is shown", [letters.marked, root.gui_get_focus_owner(),
		input_view(0).value_labels[0].text], [X, letters, "x (24)"])


func check_learning_lock() -> void:
	await open_letter_training()
	var parts := await wire_letter_model()
	var panel := level.training_panel
	type_into(panel.step_size, "5")
	type_into(panel.rounds, "100000")
	expect("100,000 rounds can be read in full", panel.rounds.get_theme_font(&"font").get_string_size(
		panel.rounds.text, HORIZONTAL_ALIGNMENT_LEFT, -1, panel.rounds.get_theme_font_size(&"font_size")
	).x < panel.rounds.size.x - 10, true)
	player.click(player.center(level.run_button))
	await wait_for_round(50)
	player.click(player.center(level.run_button))
	var paused_at := panel.training.rounds_done()
	var locked := [dials_of(parts[1]), parts[1].position, wires_into(parts[2])]
	for frame in 5:
		await process_frame
	expect("a paused training stands still", [panel.is_paused(), panel.training.rounds_done()], [true, paused_at])
	player.click(player.center(parts[1].remove_button))
	player.click(player.center(parts[2].input_ports[0]))
	player.click(player.center(level.reset.ask_button))
	for field: NumberField in [panel.step_size, panel.rounds]:
		player.click(player.center(field))
		player.type("7")
	expect("nothing can be changed", [[dials_of(parts[1]), parts[1].position, wires_into(parts[2])] == locked,
		board.parts.get_child_count(), level.reset.choices.is_visible_in_tree(), panel.step_size.text, panel.rounds.text],
		[true, 3, false, "5", "100000"])
	var letters := level.gaps.letters
	player.click(letters.global_position + letters.box_of(1).get_center())
	expect("another letter can still be looked at", input_view(0).value_labels[0].text, "a (1)")
	player.click(player.center(level.run_button))
	await wait_for_round(paused_at + 5)
	player.click(player.center(level.stop_button))
	expect("Stop ends training and says how far it got", [
		panel.is_training(), level.message.text.begins_with("In "), level.stop_button.visible, board.is_locked
	], [false, true, false, false])


func check_learning_restart() -> void:
	var before := dials_of(board.parts.get_child(1))
	player.click(player.center(level.run_button))
	await wait_for_round(200)
	level.training_panel.seconds_since_save = TrainingPanel.SECONDS_BETWEEN_SAVES
	await process_frame
	expect("training saves its dials while it runs", [
		level.training_panel.is_training(), saved_letter_dials() == before
	], [true, false])
	var last_shown := []
	var layer: WideLayerView = board.parts.get_child(1)
	board.tree_exiting.connect(func() -> void: last_shown.append_array(dials_of(layer)))
	await restart()
	expect("closing the game in the middle keeps all 756 dials", [last_shown.size(), saved_letter_dials() == last_shown],
		[756, true])
	await choose_level(LETTER_MODEL)
	expect("the trained dials are on the board", dials_of(board.parts.get_child(1)) == last_shown, true)
	Engine.time_scale = 4.0
	type_into(level.training_panel.step_size, "10")
	type_into(level.training_panel.rounds, "10000")
	player.click(player.center(level.run_button))
	await wait_for_training_to_end()
	expect("training goes on from there", main.campaign.is_solved(LETTER_MODEL), true)
	await restart()
	expect("the letter model survives a restart", main.campaign.toolbox_titles().has("Letter model"), true)


func open_letter_training() -> void:
	Engine.time_scale = 1.0
	await start_game(write_levels({
		"2-08.toml": FileAccess.get_file_as_string("res://levels/2-08.toml"),
		"3-09.toml": FileAccess.get_file_as_string("res://levels/3-09.toml").replace(
			'parts = ["letter_layer"]',
			'parts = ["letter_layer", "divide", "letter_input", "count_table", "surprise", "entropy_meter",'
			+ ' "softmax", "letter_error", "subtract", "letter_error_backward", %s]' % PARTS_BEFORE_CHAPTER_3
		),
	}), new_save_path())
	main.campaign.run_loop(0, PackedStringArray(["guess", "blame", "turn", "clear"]))
	main.map.refresh()
	await choose_level(LETTER_MODEL)
	Engine.time_scale = 4.0


func wire_letter_model() -> Array[PartView]:
	return await wire_chain(["Letter input", "Letter layer", "Softmax"])


func wire_chain(titles: Array[String]) -> Array[PartView]:
	var parts: Array[PartView] = []
	var source := input_view(0)
	for title in titles:
		var part := add_titled(title)
		await drag_wire(source, part.input_ports[0])
		parts.append(part)
		source = part
	await drag_wire(source, output_view(0).input_ports[0])
	return parts


func check_name_model() -> void:
	await open_name_training()
	var panel := level.training_panel
	expect("the score to reach is below the best with one letter", [level.title.text, level.average_error.text,
		level.error_goal.text], ["3.10 Longer memory", "Average error –",
		"Get it below 2.3, the limit. One letter can’t get below 2.3939"])
	expect("a case shows three letters and what came next", card(0).text,
		"Case 1\nlast letters\u00a0c, q, u\ncounted most e 0.7\nchances –")
	await resize_window(DESKTOP_WINDOW)
	player.click(player.center(level.run_button))
	expect("an unwired name machine is not trained", level.message.text, "Nothing is reaching “chances” yet.")
	var parts := await wire_name_model()
	expect("the parts of the name model fit side by side", overlapping_parts(), 0)
	expect("no text overlaps on the name model", crowded_views(), [])
	var lengths := list_lengths()
	lengths.sort()
	expect("the wires say how long their lists are", lengths, [3, 27, 27, 81, 128, 128])
	expect("the pictures have a dot for every dial", [parts[1].picture.size, parts[1].picture.shades.size(),
		parts[3].picture.size, parts[3].picture.shades.size()], [Vector2(128, 82), 10496, Vector2(108, 129), 3483])
	expect("with all dials at 0 every symbol gets the same chance", level.average_error.text, "Average error 3.2958")
	player.click(player.center(level.run_button))
	expect("a hidden layer at 0 is refused with a reason", [level.message.text.begins_with(
		"Every dial in your Hidden layer is at 0"), board.is_locked], [true, false])
	var flat: PackedByteArray = parts[1].picture.shades
	player.click(player.center(panel.next_seed_button))
	expect("new starting dials fill both layers", [panel.seed_field.text, parts[1].picture.shades == flat,
		level.average_error.text == "Average error 3.2958"], ["1", false, false])
	expect("no text overlaps with starting dials", crowded_views(), [])
	await picture("names-started")

	type_into(panel.step_size, "0.1")
	type_into(panel.rounds, "10")
	player.click(player.center(level.run_button))
	await wait_for_training_to_end()
	expect("a run that falls short says what to try", [level.message.text.begins_with("In 10 rounds the average error"),
		level.message.text.ends_with("with more rounds or a bigger step size."), main.campaign.is_solved(NAME_MODEL)],
		[true, true, false])
	type_into(panel.step_size, "2")
	type_into(panel.rounds, "150")
	player.click(player.center(level.run_button))
	var errors_seen := {}
	while panel.is_training():
		errors_seen[shown_error()] = true
		if errors_seen.size() == 20:
			await picture("names-training")
		await process_frame
	expect("the error is seen falling on the way", errors_seen.size() > 20, true)
	expect("three letters beat every machine with one", [main.campaign.is_solved(NAME_MODEL), shown_error() < 2.3,
		level.message.text.contains("A machine that sees only one letter can never get below 2.3939."),
		level.message.text.ends_with("Name model is now in your toolbox.")], [true, true, true, true])
	expect("no text overlaps on the trained name model", crowded_views(), [])
	expect("a trained chance is read letter by letter", places_read().size(), 27)
	expect("no chance is cut off", places_cut_off(), [])
	await picture("names-desktop")
	await resize_window(LAPTOP_WINDOW)
	await picture("names-laptop")
	await resize_window(ROOMY_WINDOW)
	await picture("names-roomy")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the name level fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	for shown: Control in [panel.step_size, panel.seed_field, panel.progress, level.list_reader]:
		expect("the settings and the list fit beside the name model",
			main.get_global_rect().encloses(shown.get_global_rect()), true)
	await picture("names-smallest")


func check_toolbox() -> void:
	await open_name_training()
	var toolbox := board.toolbox
	for extent: Vector2 in [ROOMY_WINDOW, Vector2(Main.SMALLEST_WINDOW)]:
		await resize_window(extent)
		var room := "at %d × %d" % [extent.x, extent.y]
		var button_height := toolbox.more_button.size.y
		expect("31 parts take two rows %s" % room, [titles_offered().size(), toolbox.size.y],
			[31, button_height * 2 + toolbox.rows.get_theme_constant(&"v_separation")])
		expect("the toolbox stays inside the level %s" % room, buttons_outside(toolbox.rows), [])
		expect("the parts of the level come first %s" % room, in_view(toolbox.rows).slice(0, 3),
			["Context input", "Hidden layer", "Score layer"])
		player.click(player.center(toolbox.more_button))
		await process_frame
		await process_frame
		expect("the drawer opens over the board %s" % room, [toolbox.drawer.is_visible_in_tree(),
			board.surface.get_global_rect().encloses(toolbox.drawer.get_global_rect())], [true, true])
		expect("every part is either in the rows or in the drawer %s" % room,
			in_view(toolbox.rows).slice(0, -1) + in_view(toolbox.drawer_rows), titles_offered())
		await picture("toolbox-open-%d" % int(extent.x))
		await walk_through_drawer(room)
		await use_drawer_with_mouse(room)
	player.click(player.center(toolbox.more_button))
	await resize_window(DESKTOP_WINDOW * 3)
	expect("a window with room for every part needs no drawer", [toolbox.more_button.visible,
		toolbox.drawer.visible, in_view(toolbox.rows)], [false, false, titles_offered()])


func check_first_toolbox() -> void:
	await open_only_level(FileAccess.get_file_as_string("res://levels/1-07.toml").replace("parts = []",
		'parts = ["dial", "multiply", "add", "error", "average_error", "several_dials", "total", "dot", "neuron"]'))
	for extent: Vector2 in [ROOMY_WINDOW, Vector2(Main.SMALLEST_WINDOW)]:
		await resize_window(extent)
		expect("chapter 1 shows all its parts at %d × %d" % [extent.x, extent.y],
			[in_view(board.toolbox.rows), buttons_outside(board.toolbox.rows)], [titles_offered(), []])
	await picture("toolbox-chapter-1")


func walk_through_drawer(room: String) -> void:
	var toolbox := board.toolbox
	var reached := []
	var hidden := []
	for button in toolbox.drawer_buttons.slice(toolbox.count_in_rows):
		reached.append(root.gui_get_focus_owner() == button)
		await process_frame
		if not toolbox.drawer.get_global_rect().encloses(button.get_global_rect()):
			hidden.append(button.text)
		player.press(KEY_TAB)
	expect("Tab goes through the whole drawer %s" % room, reached.has(false), false)
	expect("a part reached with Tab is in view %s" % room, hidden, [])
	expect("Tab leads on to the board and closes the drawer %s" % room, [
		root.gui_get_focus_owner(), toolbox.drawer.visible], [input_view(0).output_ports[0], false])
	player.press(KEY_TAB, true)
	expect("Shift and Tab lead back to the toolbox %s" % room, root.gui_get_focus_owner(), toolbox.more_button)
	player.press(KEY_ENTER)
	player.press(KEY_TAB, true)
	expect("the button is the way out of the drawer %s" % room, [
		root.gui_get_focus_owner(), toolbox.drawer.visible], [toolbox.more_button, true])
	reach(toolbox.drawer_buttons[-1])
	expect("the drawer says how to use it %s" % room, board.help.text, BoardView.HELP_DRAWER)
	player.press(KEY_ESCAPE)
	expect("Escape closes the drawer %s" % room, [toolbox.drawer.visible, root.gui_get_focus_owner()],
		[false, toolbox.more_button])
	for is_open: bool in [true, false]:
		ScreenReader.use(toolbox.more_button, CLICK)
		expect("a screen reader opens and closes the drawer %s" % room, toolbox.drawer.visible, is_open)


func use_drawer_with_mouse(room: String) -> void:
	var toolbox := board.toolbox
	var count := board.parts.get_child_count()
	player.click(player.center(toolbox.more_button))
	await process_frame
	await process_frame
	var softmax := toolbox.drawer_buttons[titles_offered().find("Softmax")]
	for turn in 20:
		if toolbox.drawer.get_global_rect().encloses(softmax.get_global_rect()):
			break
		player.turn_wheel(player.center(toolbox.drawer), MOUSE_BUTTON_WHEEL_DOWN)
		await process_frame
	player.click(player.center(softmax))
	expect("a click in the drawer adds the part and closes it %s" % room, [
		board.parts.get_child_count(), toolbox.drawer.visible, root.gui_get_focus_owner()
	], [count + 1, false, board.parts.get_child(-1)])
	expect("the part is the one that was clicked %s" % room,
		(board.parts.get_child(-1) as PartView).title, "Softmax")
	player.click(player.center(toolbox.more_button))
	player.click(player.center(toolbox.more_button))
	expect("the same button closes the drawer %s" % room, toolbox.drawer.visible, false)
	player.click(player.center(toolbox.more_button))
	await process_frame
	await process_frame
	player.click(player.center(level.brief))
	expect("a click beside the board closes the drawer %s" % room, [
		toolbox.drawer.visible, board.parts.get_child_count()
	], [false, count + 1])


func in_view(rows: HFlowContainer) -> Array:
	return shown_buttons(rows).map(func(button: Button) -> String: return button.text)


func shown_buttons(rows: HFlowContainer) -> Array:
	return rows.get_children().filter(func(button: Button) -> bool: return button.visible)


func buttons_outside(rows: HFlowContainer) -> Array:
	return shown_buttons(rows).filter(func(button: Button) -> bool:
		return not rows.get_global_rect().encloses(button.get_global_rect()))


func check_machines_in_smallest_window() -> void:
	await build_wide_machines(Vector2(Main.SMALLEST_WINDOW))


func check_machines_in_roomy_window() -> void:
	await build_wide_machines(ROOMY_WINDOW)


func check_machines_on_laptop() -> void:
	await build_wide_machines(WIDESCREEN_LAPTOP)


func build_wide_machines(extent: Vector2) -> void:
	for file_name: String in WIDE_MACHINES:
		var place := "%s at %d × %d" % [file_name, extent.x, extent.y]
		await open_wide_level(file_name, extent)
		var parts := await build_machine(WIDE_MACHINES[file_name])
		expect("no part of %s lies over another" % place, overlapping_parts(), 0)
		expect("no part of %s lies under an end" % place, parts_at_ends(), [])
		expect("every wire of %s is there" % place, board.wire_layer.wires.size(),
			WIDE_MACHINES[file_name].wires.size())
		await picture("wide-%s-%d" % [file_name, int(extent.x)])
		if level.level.has_training():
			await train_wide_machine(place)
			continue
		for part in parts:
			if part is DialView:
				type_setting(part, "-1")
		await scroll_page_to(level.run_button)
		player.click(player.center(level.run_button))
		expect("%s is solved" % place, main.campaign.is_solved(WIDE_LEVEL), true)


func open_wide_level(file_name: String, extent: Vector2) -> void:
	var lines := FileAccess.get_file_as_string("res://levels/%s.toml" % file_name).split("\n")
	for index in lines.size():
		if lines[index].begins_with("parts = "):
			lines[index] = EVERY_PART % PARTS_BEFORE_CHAPTER_3
	await open_with_trainer({"3-10.toml": "\n".join(lines)})
	await choose_level(WIDE_LEVEL)
	await resize_window(extent)


func build_machine(machine: Dictionary) -> Array[PartView]:
	var parts: Array[PartView] = []
	for title: String in machine.parts:
		parts.append(add_titled(title))
		await process_frame
		expect("%s is in view once added" % title, is_on_view(parts[-1]), true)
	for wire: Array in machine.wires:
		var source := wire_end(board.inputs.get_children() + parts, wire[0])
		var target := wire_end(parts + board.outputs.get_children(), wire[2])
		await drag_wire(source, target.input_ports[wire[3]], wire[1])
	return parts


func wire_end(views: Array, index: int) -> NodeView:
	return views[index]


func parts_at_ends() -> Array:
	var ends := board.inputs.get_children() + board.outputs.get_children()
	return board.parts.get_children().filter(func(part: PartView) -> bool:
		return ends.any(func(end: NodeView) -> bool: return end.get_rect().intersects(part.get_rect()))
	).map(func(part: PartView) -> String: return part.title)


func train_wide_machine(place: String) -> void:
	if level.training_panel.starting_dials.visible:
		player.click(player.center(level.training_panel.next_seed_button))
	await scroll_page_to(level.run_button)
	player.click(player.center(level.run_button))
	expect("%s trains" % place, level.training_panel.is_training(), true)
	await wait_for_round(3)
	player.click(player.center(level.stop_button))
	await process_frame
	await process_frame
	expect("the result of %s is in view" % place, [level.message.text.begins_with("In "),
		level.work.get_global_rect().encloses(level.message.get_global_rect())], [true, true])


func check_looking_around_while_training() -> void:
	await open_wide_level("3-10", Vector2(Main.SMALLEST_WINDOW))
	await build_machine(WIDE_MACHINES["3-10"])
	player.click(player.center(level.training_panel.next_seed_button))
	type_into(level.training_panel.rounds, "5000")
	await scroll_page_to(level.run_button)
	player.click(player.center(level.run_button))
	await wait_for_round(3)
	var arranged := [board.places(), board.wire_layer.wires.size()]
	var scroll := board.scroll
	reach(scroll)
	expect("the locked board says how to look around", board.help.text, BoardView.HELP_VIEW)
	var unmoved := [level.goal.global_position.x, scroll.global_position.x, scroll.size]
	for view: ScrollView in [level.work, level.brief]:
		reach(view)
		await process_frame
		await process_frame
		expect("the focus moves nothing sideways",
			[level.goal.global_position.x, scroll.global_position.x, scroll.size], unmoved)
	reach(scroll)
	expect("only the view with the focus is outlined", [scroll.draw_focus_border, level.work.draw_focus_border],
		[true, false])
	await scroll_to(input_view(0))
	player.press(KEY_RIGHT)
	expect("arrow keys move the view of a locked board", scroll.scroll_horizontal > 0, true)
	await scroll_to(output_view(0))
	var before := scroll.scroll_horizontal
	player.drag(board_view().get_center(), board_view().get_center() + Vector2(150, 0))
	expect("a locked board can be dragged along", scroll.scroll_horizontal, before - 150)
	await process_frame
	var bar := scroll.get_h_scroll_bar()
	var grip := bar.global_position + bar.size * Vector2((bar.value + bar.page / 2) / bar.max_value, 0.5)
	player.drag(grip, grip - Vector2(100, 0))
	expect("its scroll bar still works", scroll.scroll_horizontal < before - 150, true)
	await scroll_to(input_view(0))
	level.work.scroll_vertical = 0
	await process_frame
	var along := scroll.scroll_horizontal
	player.turn_wheel(board_view().get_center(), MOUSE_BUTTON_WHEEL_DOWN)
	expect("the wheel scrolls the page before the board", [level.work.scroll_vertical > 0,
		scroll.scroll_horizontal], [true, along])
	player.turn_wheel(board_view().get_center(), MOUSE_BUTTON_WHEEL_DOWN, true)
	expect("Shift turns the wheel sideways", scroll.scroll_horizontal > along, true)
	expect("looking around changes nothing", [board.places(), board.wire_layer.wires.size(),
		level.training_panel.is_training()], arranged + [true])
	await scroll_page_to(level.stop_button)
	player.click(player.center(level.stop_button))
	await process_frame
	ScreenReader.use(board.toolbox.more_button, CLICK)
	expect("the drawer opens again after training", board.toolbox.drawer.visible, true)
	ScreenReader.use(level.run_button, CLICK)
	expect("training from a screen reader puts the drawer away", [level.training_panel.is_training(),
		board.toolbox.drawer.visible], [true, false])
	level.stop_training()


func check_wide_board_by_keyboard() -> void:
	await open_wide_level("3-10", Vector2(Main.SMALLEST_WINDOW))
	var machine: Dictionary = WIDE_MACHINES["3-10"]
	var parts: Array[PartView] = []
	for title: String in machine.parts:
		parts.append(add_titled(title))
	for wire: Array in machine.wires:
		var outlet := wire_end(board.inputs.get_children() + parts, wire[0]).output_ports[0]
		var target := wire_end(parts + board.outputs.get_children(), wire[2]).input_ports[0]
		for port: Port in [outlet, target]:
			reach(port)
			await process_frame
			await process_frame
			expect("the focus brings %s into view" % port.title, is_on_view(port), true)
			player.press(KEY_ENTER)
	expect("a wide machine is wired by keyboard", board.wire_layer.wires.size(), machine.wires.size())
	reach(parts[-1])
	for press in 20:
		player.press(KEY_RIGHT)
		await process_frame
	await process_frame
	expect("a part moved by keyboard stays in view", is_on_view(parts[-1]), true)
	expect("the output makes way for it", parts_at_ends(), [])
	expect("a screen reader finds all of a part in view", ScreenReader.part_in_view(parts[-1]),
		Rect2(Vector2.ZERO, parts[-1].size))
	expect("some parts are out of view", is_on_view(input_view(0)), false)
	expect("a screen reader finds nothing beside the board", found_beside_board(), [])


func found_beside_board() -> Array:
	var view := board.scroll.get_global_rect().grow(1)
	return board.field.find_children("*", "Control", true, false).filter(func(control: Control) -> bool:
		var part := ScreenReader.part_in_view(control)
		return not view.encloses(Rect2(control.global_position + part.position, part.size))
	).map(path_in_game)


func check_old_arrangement() -> void:
	await open_wide_level("2-06", ROOMY_WINDOW)
	var machine: Dictionary = WIDE_MACHINES["2-06"]
	var old := main.campaign.board(WIDE_LEVEL)
	for kind: String in ["error_backward", "add_backward", "total_backward", "multiply_backward"]:
		old.add_part(kind)
	var places := PackedVector2Array([
		Vector2(208, 40), Vector2(1100, 56), Vector2(900, 330), Vector2(500, 420)
	])
	main.campaign.keep_board(WIDE_LEVEL, old, places)
	await restart()
	await resize_window(Vector2(Main.SMALLEST_WINDOW))
	await choose_level(WIDE_LEVEL)
	expect("an old board keeps its arrangement in a small window", board.places(), places)
	expect("nothing on it is covered", [overlapping_parts(), parts_at_ends()], [0, []])
	expect("the window keeps its size", main.size, Vector2(Main.SMALLEST_WINDOW))
	await picture("old-arrangement")
	var parts: Array = board.parts.get_children()
	for wire: Array in machine.wires:
		await drag_wire(wire_end(board.inputs.get_children() + parts, wire[0]),
			wire_end(parts + board.outputs.get_children(), wire[2]).input_ports[wire[3]], wire[1])
	expect("it can be wired by mouse", board.wire_layer.wires.size(), machine.wires.size())
	expect("wiring moves nothing", [board.places(), main.campaign.places(WIDE_LEVEL)], [places, places])

	var moved: PartView = parts[1]
	await scroll_to(moved.remove_button)
	var grip := moved.global_position + Vector2(60, 100)
	player.move_mouse(grip)
	player.set_button(grip, true)
	var field_before := board.field.size.x
	for step in 30:
		player.move_mouse(Vector2(board_view().end.x - 4, grip.y), true)
		await process_frame
	player.set_button(Vector2(board_view().end.x - 4, grip.y), false)
	await process_frame
	await process_frame
	expect("a part dropped on an end pushes it aside", [parts_at_ends(), board.field.size.x > field_before], [[], true])
	expect("its new place is saved", main.campaign.places(WIDE_LEVEL)[1], moved.position)

	await scroll_to(parts[0].input_ports[0])
	grip = parts[0].global_position + Vector2(60, 12)
	var edge := Vector2(board_view().end.x - 4, grip.y)
	player.move_mouse(grip)
	player.set_button(grip, true)
	player.move_mouse(edge, true)
	player.press(KEY_DELETE)
	player.set_button(edge, false)
	expect("a part can be deleted while it is carried", board.parts.get_child_count(), parts.size() - 1)
	await process_frame
	var looked_at := board.scroll.scroll_horizontal
	for frame in 5:
		await process_frame
	expect("the view stands still once the carried part is gone", board.scroll.scroll_horizontal, looked_at)


func check_name_lock() -> void:
	await open_name_training()
	await resize_window(DESKTOP_WINDOW)
	var parts := await wire_name_model()
	var panel := level.training_panel
	player.click(player.center(panel.next_seed_button))
	type_into(panel.step_size, "2")
	type_into(panel.rounds, "5000")
	player.click(player.center(level.run_button))
	await wait_for_round(5)
	player.click(player.center(level.run_button))
	var paused_at := panel.training.rounds_done()
	var locked := [dials_of(parts[1]), dials_of(parts[3]), parts[1].position, wires_into(parts[2])]
	await create_timer(0.3).timeout
	expect("paused name training stands still", [panel.is_paused(), panel.training.rounds_done()], [true, paused_at])
	player.click(player.center(parts[4].remove_button))
	player.click(player.center(board.toolbox.more_button))
	expect("the drawer stays shut while names are learned", board.toolbox.drawer.visible, false)
	player.click(player.center(parts[2].input_ports[0]))
	player.click(player.center(panel.next_seed_button))
	player.click(player.center(level.reset.ask_button))
	expect("nothing can be changed while names are learned", [
		[dials_of(parts[1]), dials_of(parts[3]), parts[1].position, wires_into(parts[2])] == locked,
		board.parts.get_child_count(), level.reset.choices.is_visible_in_tree(), panel.seed_field.text
	], [true, 5, false, "1"])
	player.click(player.center(card(1)))
	expect("another case can still be looked at", input_view(0).value_labels[0].text, "end, end, q")
	player.click(player.center(level.run_button))
	await wait_for_round(paused_at + 5)
	player.click(player.center(level.stop_button))
	expect("Stop ends the thread's training too", [panel.is_training(), level.message.text.begins_with("In "),
		level.stop_button.visible, board.is_locked], [false, true, false, false])
	expect("the best dials are on the board and in the save", [dials_of(parts[1]), dials_of(parts[3])] == saved_name_dials(),
		true)


func check_name_restart() -> void:
	await resize_window(ROOMY_WINDOW)
	var before := saved_name_dials()
	train_by_keyboard()
	var longest := 0
	while level.training_panel.training.rounds_done() < 60:
		var started := Time.get_ticks_msec()
		await process_frame
		longest = maxi(longest, Time.get_ticks_msec() - started)
	expect("no frame waits long for training (%d ms)" % longest, longest < LONGEST_FRAME_IN_MILLISECONDS, true)
	level.training_panel.seconds_since_save = TrainingPanel.SECONDS_BETWEEN_SAVES
	await process_frame
	expect("name training saves its dials while it runs", [
		level.training_panel.is_training(), main.campaign.save_problem(), saved_name_dials() == before
	], [true, "", false])
	level.leave()
	await process_frame
	var left_with := saved_name_dials()
	expect("leaving keeps the dials", left_with == before, false)
	await choose_level(NAME_MODEL)
	expect("they are back on the board", board_name_dials() == left_with, true)
	train_by_keyboard()
	await wait_for_round(5)
	var kept := []
	var training := level.training_panel.training
	board.tree_exiting.connect(func() -> void:
		training.keep_dials(board.board)
		kept.append_array(board_name_dials())
	)
	await restart()
	expect("closing the game in the middle keeps the best 13,979 dials", [kept.map(
		func(dials: Array) -> int: return dials.size()), saved_name_dials() == kept], [[10496, 3483], true])


func check_damaged_dials() -> void:
	var folder := main.save_path.get_basename() + ".dials"
	var files := DirAccess.get_files_at(folder)
	expect("each layer has a file of dials", files.size(), 2)
	var path := folder.path_join(files[0])
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_string("damaged")
	file.close()
	await restart()
	var kept := path.get_basename() + ".damaged-1.dials"
	expect("damaged dials are reported", [main.map.notice.is_visible_in_tree(), main.map.notice.text.contains("3.10"),
		main.map.notice.text.contains(kept)], [true, true, true])
	expect("the damaged dials are kept", FileAccess.get_file_as_string(kept), "damaged")
	await picture("names-damaged-dials")
	await choose_level(NAME_MODEL)
	expect("the wiring is still there", [board.parts.get_child_count(), list_lengths().size()], [5, 6])


func check_memorizing() -> void:
	await open_with_trainer({
		"3-10.toml": names_level("3-10.toml", "2.05", "3.2"),
		"3-11.toml": names_level("3-11.toml", "2.36", "2.36"),
	})
	await choose_level(NAME_MODEL)
	await resize_window(DESKTOP_WINDOW)
	await wire_name_model()
	player.click(player.center(level.training_panel.next_seed_button))
	type_into(level.training_panel.rounds, "20")
	player.click(player.center(level.run_button))
	await wait_for_training_to_end()
	var name_model := saved_name_dials()
	player.click(player.center(level.next_button))
	await enter_level()

	var panel := level.training_panel
	expect("the machine from 3.10 waits with every dial at 0", [level.title.text, list_lengths().size(),
		level.average_error.text, level.error_goal.text], ["3.11 Learned or memorized?", 6, "Held-out error 3.2958",
		"Get it below 2.36, the limit. On its 500 names: 3.2958"])
	expect("a case shows what comes next in the held-out names", card(0).text.contains("held out most end 0.5"), true)
	expect("no text overlaps before training", crowded_views(), [])
	player.click(player.center(level.run_button))
	expect("dials at 0 are refused with a reason", [level.message.text.begins_with(
		"Every dial in your Hidden layer is at 0"), board.is_locked], [true, false])
	await picture("memorizing-start")

	player.click(player.center(panel.next_seed_button))
	type_into(panel.step_size, "20")
	player.click(player.center(level.run_button))
	await wait_for_training_to_end()
	expect("a step size that runs away stays below the legend", [level.message.text.begins_with("The error ran away"),
		heights_of(panel.plot.errors + panel.plot.held_out_errors).min() >= panel.plot.room().position.y], [true, true])
	await picture("memorizing-ran-away")
	type_into(panel.step_size, "2")
	player.click(player.center(panel.next_seed_button))
	player.click(player.center(level.run_button))
	await wait_for_round(400)
	var training := panel.training
	expect("both errors are drawn while it trains", [panel.plot.errors.size() == panel.plot.held_out_errors.size(),
		panel.plot.held_out_errors.size() > 100, shown_error() > 2.3], [true, true, true])
	await picture("memorizing-training")
	await wait_for_training_to_end()
	var held_out := heights_of(training.held_out_error_points())
	var lowest := held_out.max() as float
	var lowest_at := held_out.find(lowest)
	expect("the error on held-out names is seen turning upward", [lowest_at > 0 and lowest_at < held_out.size() / 2,
		lowest - held_out[-1] > 15.0], [true, true])
	var trained := heights_of(training.error_points())
	expect("the error on its own names keeps falling", trained[-1] - trained[lowest_at] > 15.0, true)
	expect("both lines stay inside the plot", held_out.min() >= panel.plot.room().position.y
		and trained.max() <= panel.plot.room().end.y, true)
	expect("the lowest training error alone fails with a reason", [main.campaign.is_solved(HELD_OUT),
		level.message.text.contains("learning its 500 names by heart"),
		level.message.text.ends_with("choose “New starting dials” and train for fewer rounds.")], [false, true, true])
	for case_index in level.level.visible_cases():
		expect("no chance is missing from a case", card(case_index).text.contains("–"), false)
	expect("the machine expects the “l” of “adele” after “ade”", card(0).text.contains("chances most l 0."), true)
	await picture("memorizing-desktop")
	await resize_window(LAPTOP_WINDOW)
	await picture("memorizing-laptop")
	await resize_window(ROOMY_WINDOW)
	await picture("memorizing-roomy")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("the level fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	await picture("memorizing-smallest")
	await resize_window(DESKTOP_WINDOW)

	player.click(player.center(panel.next_seed_button))
	type_into(panel.rounds, "150")
	player.click(player.center(level.run_button))
	await wait_for_training_to_end()
	expect("stopping before it memorizes passes", [main.campaign.is_solved(HELD_OUT), shown_error() < 2.36,
		level.message.text.ends_with("Test split is now in your toolbox.")], [true, true, true])
	await picture("memorizing-solved")
	expect("the name model from 3.10 is left alone", saved_name_dials() == name_model, true)

	reach(level.reset.ask_button)
	player.press(KEY_ENTER)
	expect("the warning says what comes back", level.reset.warning_label.text, LevelView.HELD_OUT_RESET_WARNING)
	reach(level.reset.confirm_button)
	player.press(KEY_ENTER)
	await enter_level()
	expect("starting over brings the untrained machine back", [main.campaign.is_solved(HELD_OUT), list_lengths().size(),
		level.average_error.text], [false, 6, "Held-out error 3.2958"])


func heights_of(points: PackedVector2Array) -> Array:
	return Array(points).map(func(point: Vector2) -> float: return level.training_panel.plot.place_of(point).y)


func train_by_keyboard() -> void:
	reach(level.run_button)
	player.press(KEY_ENTER)


func open_name_training() -> void:
	await open_with_trainer({"3-10.toml": names_level("3-10.toml", "2.05", "2.3")})
	await choose_level(NAME_MODEL)


func open_with_trainer(levels: Dictionary[String, String]) -> void:
	Engine.time_scale = 1.0
	levels["2-08.toml"] = FileAccess.get_file_as_string("res://levels/2-08.toml")
	await start_game(write_levels(levels), new_save_path())
	main.campaign.run_loop(0, PackedStringArray(["guess", "blame", "turn", "clear"]))
	main.map.refresh()
	await process_frame


func names_level(file_name: String, limit: String, new_limit: String) -> String:
	return FileAccess.get_file_as_string("res://levels/" + file_name).replace(
		"error_limit = " + limit, "error_limit = " + new_limit
	).replace(
		'"score_layer"]',
		'"score_layer", %s, "letter_input", "divide", "count_table", "surprise", "entropy_meter",'
		% PARTS_BEFORE_CHAPTER_3
		+ ' "softmax", "letter_error", "subtract", "letter_error_backward"]'
	)


func wire_name_model() -> Array[PartView]:
	return await wire_chain(["Context input", "Hidden layer", "Bend", "Score layer", "Softmax"])


func board_name_dials() -> Array:
	return [dials_of(board.parts.get_child(1)), dials_of(board.parts.get_child(3))]


func saved_name_dials() -> Array:
	var saved := main.campaign.board(NAME_MODEL)
	return [1, 3].map(func(layer: int) -> Array: return saved_dials_of(saved, saved.part_nodes()[layer]))


func dials_of(part: PartView) -> Array:
	return range(board.board.dial_count(part.node_id)).map(
		func(dial: int) -> float: return board.board.setting_of(part.node_id, dial)
	)


func saved_letter_dials() -> Array:
	var saved := main.campaign.board(LETTER_MODEL)
	return saved_dials_of(saved, saved.part_nodes()[1])


func saved_dials_of(saved: Board, part: int) -> Array:
	return range(saved.dial_count(part)).map(func(dial: int) -> float: return saved.setting_of(part, dial))


func shown_error() -> float:
	return level.average_error.text.get_slice(" ", 2).to_float()


func gaps_shown() -> Array:
	return Array(level.gaps.letters.texts)


func unusable_numbers(shown: BoardView) -> Array:
	var texts := []
	for view: NodeView in shown.views.values():
		texts.append_array(view.value_labels.map(func(label: Label) -> String: return label.text))
	return texts.filter(func(text: String) -> bool: return "too big" in text or "no answer" in text)


func check_code_by_mouse() -> void:
	await start_game(write_levels(levels_with_code()), new_save_path())
	await choose_level(0)
	var editor := level.code.editor
	expect("the code level opens", level.title.text, "3.3 Roll the dice")
	expect("there is no board to wire", board.is_visible_in_tree(), false)
	expect("there is code to start from", editor.get_line(0), RIGHT_PICKER[0])
	expect("a case shows its chances", card(0).text, "Case 1\nchances after “q”\nmost u 0.97\npicks –")
	expect("the chances are read letter by letter", [places_read().size(), places_read()[U]], [27, "u 0.97"])
	await picture("code-start")
	await run_code()
	expect("the first code never looks at the roll", level.message.text.ends_with(
		"The roll made no difference."), true)
	expect("the heading of the counts fits", [level.list_reader.heading.text, text_box(level.list_reader.heading).size.x
		< level.list_reader.size.x], ["Chance and picks after the end mark", true])
	expect("the clearest miss is shown", [card(1).button_pressed, places_read()[0]], [true, "end 0, 100×"])
	expect("every case says how it went", level.cases.get_children().map(
		func(shown: CaseCard) -> CaseCard.Verdict: return shown.verdict
	), [CaseCard.Verdict.MISSED, CaseCard.Verdict.MISSED, CaseCard.Verdict.MISSED])
	await picture("code-ignores-the-roll")

	await write_code(["def pick(chances, roll):", "    if roll < 0.5", "        return 0", "    return 1"])
	expect("changing the code clears the last test", [level.message.text, card(1).text.ends_with("picks –"),
		places_read()[0]], ["", true, "end 0"])
	await run_code()
	expect("a mistake names its line", level.message.text.begins_with("Line 2: There should be a “:”"), true)
	expect("a mistake marks its line", marked_lines(), [1])
	expect("the current line doesn't hide the mark", editor.highlight_current_line, false)
	expect("the caret goes to the mistake", editor.get_caret_line(), 1)
	await picture("code-mistake")
	player.click(player.center(editor))
	player.type("x")
	await process_frame
	expect("typing takes the mark away", [marked_lines(), editor.highlight_current_line], [[], true])
	await write_code(["def pick(chances, roll):", "    while True:", "        roll = 0"])
	await run_code()
	expect("endless code is stopped", level.message.text.contains("so the code was stopped"), true)
	expect("endless code marks its loop", marked_lines(), [1])
	expect("the case it stopped in is marked", [card(0).verdict, card(1).verdict],
		[CaseCard.Verdict.MISSED, CaseCard.Verdict.UNTESTED])

	await write_code(["def pick(chances, roll):", "    return chances[0]"])
	await run_code()
	expect("a chance is not a letter", level.message.text.contains("That is a letter’s chance"), true)
	expect("nothing is solved yet", main.campaign.is_solved(0), false)
	await write_code(RIGHT_PICKER)
	await run_code()
	expect("a right picker solves it", main.campaign.is_solved(0), true)
	expect("the Picker joins the toolbox", level.message.text.ends_with("Picker is now in your toolbox."), true)
	player.click(player.center(card(0)))
	expect("a case can be chosen after the test", places_read()[U], "u 0.97, 97×")
	expect("no count is cut off", places_cut_off(), [])
	await picture("code-solved")
	await resize_game(Main.SMALLEST_WINDOW)
	expect("code fits the smallest window", main.size, Vector2(Main.SMALLEST_WINDOW))
	await expect_places_to_fit_in_every_case()
	await picture("code-smallest")
	expect("a solved picker opens the next level", level.next_button.visible, true)


func check_code_restart() -> void:
	await write_code(["def pick("])
	level.leave()
	await process_frame
	await restart()
	expect("the Picker is on the map", parts_on_map(), ["Picker"])
	await choose_level(0)
	expect("unfinished code survives a restart", level.code.editor.text, "def pick(")
	write_code(["def pick(a, b):"])
	main.free()
	main = null
	await start_game(scratch.get_current_dir().path_join("levels-0"),
		scratch.get_current_dir().path_join("save-0/progress.toml"))
	expect("closing the game keeps the last change", main.campaign.code(0), "def pick(a, b):")
	await choose_level(0)
	write_code(["never saved"])
	level.reset.confirmed.emit()
	await enter_level()
	expect("resetting brings the first code back", [level.code.editor.text.get_slice("\n", 0),
		main.campaign.code(0) == level.code.editor.text], [RIGHT_PICKER[0], true])
	expect("resetting takes the Picker back", main.campaign.toolbox_titles().size(), 0)


func check_code_by_keyboard() -> void:
	await start_game(write_levels(levels_with_code()), new_save_path())
	await choose_level(0)
	var code := level.code
	var editor := code.editor
	var first_code := editor.text
	reach(editor)
	expect("help says how to pass the code", code.help.text, CodePanel.HELP_PASSING)
	reach(level.run_button)
	expect("Tab passes the code without changing it", editor.text, first_code)
	reach(card(0))
	player.press(KEY_TAB, true)
	expect("Shift and Tab go back to the code", editor.has_focus(true), true)
	player.press(KEY_TAB, true)
	expect("Shift and Tab leave the code again", [editor.has_focus(), editor.text], [false, first_code])

	reach(editor)
	player.press(KEY_A, false, true)
	player.press(KEY_DELETE)
	for index in RIGHT_PICKER.size():
		if index == 3:
			player.press(KEY_BACKSPACE)
			player.press(KEY_TAB)
		player.type(RIGHT_PICKER[index].strip_edges())
		if index < RIGHT_PICKER.size() - 1:
			player.press(KEY_ENTER)
	expect("the code indents itself, and Tab indents too", editor.text, "\n".join(RIGHT_PICKER))
	expect("help says how to leave the code", code.help.text, CodePanel.HELP_TYPING)
	expect("typing isn't saved at every key", main.campaign.code(0), first_code)
	await create_timer(CodePanel.SECONDS_BEFORE_SAVING + 0.2).timeout
	expect("a pause saves the code", main.campaign.code(0), editor.text)
	player.press(KEY_ENTER, false, true)
	await wait_for_picks()
	expect("Ctrl and Enter run the code", main.campaign.is_solved(0), true)
	expect("running keeps the code as it was", [editor.text, editor.has_focus(true)],
		["\n".join(RIGHT_PICKER), true])
	player.type(" ")
	player.press(KEY_ESCAPE)
	expect("Escape leaves the code", level.run_button.has_focus(true), true)
	expect("leaving the code saves it", main.campaign.code(0), "\n".join(RIGHT_PICKER) + " ")
	player.press(KEY_ENTER)
	await wait_for_picks()
	expect("Enter runs it from the button", level.message.text.begins_with("All 27 cases pass"), true)


func check_slow_code() -> void:
	var code := level.code
	var slow: Array[String] = RIGHT_PICKER.duplicate()
	slow.insert(1, "    for round in range(90000):")
	slow.insert(2, "        pass")
	await write_code(slow)
	player.click(player.center(level.run_button))
	await create_timer(CodePanel.SECONDS_BEFORE_DELAYED + 0.1).timeout
	expect("slow code runs on while the game does too", [code.is_running(), level.message.text],
		[true, LevelView.RUNNING_CODE])
	expect("the level can't be reset meanwhile", level.reset.ask_button.disabled, true)
	player.click(player.center(code.editor))
	player.type("x")
	player.press(KEY_Z, false, true)
	player.press(KEY_ENTER, false, true)
	for place: Control in [code, level.reset]:
		expect("a screen reader can ask for something in %s" % place.name, use_everything_inside(place) > 0, true)
	expect("the code can't be changed meanwhile", code.editor.text, "\n".join(slow))
	expect("a screen reader can't ask to reset meanwhile", level.reset.choices.is_visible_in_tree(), false)
	var longest := 0
	while code.is_running():
		var started := Time.get_ticks_msec()
		await process_frame
		longest = maxi(longest, Time.get_ticks_msec() - started)
	expect("no frame waits long for slow code (%d ms)" % longest, longest < LONGEST_FRAME_IN_MILLISECONDS, true)
	expect("slow code is stopped in the end", level.message.text.begins_with(
		"Your code was stopped after 50,000,000 steps in all"), true)
	expect("the code can be changed again", [code.editor.editable, level.reset.ask_button.disabled], [true, false])
	expect("the last right picker stays", main.campaign.is_solved(0), true)
	ScreenReader.use(code.editor, SET_VALUE, "pass")
	expect("a screen reader can replace the code", [code.editor.text, level.message.text], ["pass", ""])


func check_first_words() -> void:
	await open_speaking()
	var voice := level.voice_panel
	expect("the level opens with code to start from", [level.title.text, level.code.editor.get_line(0)],
		["3.12 First words", RIGHT_LOOP[0]])
	expect("a case names what its machine knows", [card(0).text, card(2).text],
		["Case 1\nknows ada\nmade –", "Case 3\nknows mia, mae, ann, anna\nmade –"])
	expect("there is no list to read and no voice yet", [level.list_reader.visible, voice.visible], [false, false])
	await run_code()
	expect("the first code starts from the wrong letters", level.message.text.begins_with(
		"Case 1: the first call of guess got [1, 1, 1], as if the name already had “aaa” in it."), true)
	expect("a case shows what was made", [card(0).verdict, card(0).text],
		[CaseCard.Verdict.MISSED, "Case 1: wrong\nknows ada\nmade only the end mark"])
	await picture("words-start")
	var still := RIGHT_LOOP.duplicate()
	still[8] = "        pass"
	await write_code(still)
	expect("changing the code clears the cases", [level.message.text, card(0).text.ends_with("made –")], ["", true])
	await run_code()
	expect("letters that never move are explained", [level.message.text.begins_with(
		"Case 1: guess got the same three letters over and over, [0, 0, 0]"), card(0).text.ends_with("never finished")],
		[true, true])
	var endless := RIGHT_LOOP.duplicate()
	endless.remove_at(6)
	endless.remove_at(5)
	await write_code(endless)
	await run_code()
	expect("a loop that ignores the end mark is explained", level.message.text.begins_with(
		"Case 1: Babbage picked the end mark after “ada”, but your code went on."), true)
	var growing := RIGHT_LOOP.duplicate()
	growing[8] = "        last.append(letter)"
	await write_code(growing)
	await run_code()
	expect("four letters are refused on their line", [marked_lines(), card(0).verdict, card(1).verdict],
		[[4], CaseCard.Verdict.MISSED, CaseCard.Verdict.UNTESTED])
	expect("nothing is solved yet", [main.campaign.is_solved(SPEAKING), level.next_button.visible], [false, false])
	var too_short := RIGHT_LOOP.duplicate()
	too_short[3] = "    for turn in range(20):"
	await write_code(too_short)
	await run_code()
	expect("an unseen case that fails joins the row", [card(3).button_pressed, card(3).verdict,
		level.message.text.begins_with("Case 15: ")], [true, CaseCard.Verdict.MISSED, true])
	await picture("words-unseen")

	await write_code(RIGHT_LOOP)
	await run_code()
	expect("a right loop gives Babbage its voice", [main.campaign.is_solved(SPEAKING), voice.is_visible_in_tree(),
		level.message.text.ends_with("Babbage’s voice is now in your toolbox.")], [true, true, true])
	expect("every case shows its names", [card(0).text, card(2).text.ends_with("made all 4")],
		["Case 1: passed\nknows ada\nmade ada", true])
	expect("twelve names are sorted into new and known", names_heard().size(), 12)
	expect("the counts add up", [voice.new_heading.text.ends_with(" of 12"), voice.known_heading.text.ends_with(" of 12")],
		[true, true])
	await picture("words-solved")
	for extent: Vector2 in [LAPTOP_WINDOW, Vector2(Main.SMALLEST_WINDOW)]:
		await resize_window(extent)
		expect("the level fits at %s" % extent, main.size, extent)
		for shown: Control in [voice.slider, voice.new_names, voice.known_names, voice.other_names]:
			expect("the voice fits beside the code at %s" % extent,
				main.get_global_rect().encloses(shown.get_global_rect()), true)
	await picture("words-smallest")
	await resize_window(ROOMY_WINDOW)


func check_temperature() -> void:
	var voice := level.voice_panel
	expect("the temperature starts at 1", [voice.slider.value, voice.reading.text], [1.0, "1.0"])
	var usual := names_heard()
	var from := grabber_of(voice.slider)
	var far_left := Vector2(voice.slider.get_global_rect().position.x - 20, from.y)
	player.move_mouse(from)
	player.set_button(from, true)
	player.move_mouse(from.lerp(far_left, 0.5), true)
	player.move_mouse(far_left, true)
	await wait_for_names()
	expect("turning it down changes the names at once", [voice.reading.text, names_heard() == usual], ["0.1", false])
	var cold := names_heard()
	expect("a turn is saved only once it ends", main.campaign.temperature(SPEAKING), 1.0)
	player.set_button(far_left, false)
	expect("letting go saves the temperature", main.campaign.temperature(SPEAKING), voice.slider.value)
	await picture("words-cold")
	reach(voice.other_names)
	reach(voice.slider)
	expect("the slider shows that it is focused", voice.slider.has_focus(true), true)
	await picture("words-temperature-focus")
	for step in 9:
		player.press(KEY_RIGHT)
	await wait_for_names()
	expect("the same temperature brings the same names back", [voice.reading.text, names_heard()], ["1.0", usual])
	for step in 12:
		player.press(KEY_RIGHT)
	await wait_for_names()
	expect("turning it up changes them too", [voice.reading.text, names_heard() in [usual, cold]], ["2.0", false])
	expect("keys save each step", main.campaign.temperature(SPEAKING), voice.slider.value)
	var letters_at := func(names: Array) -> int: return "".join(names).length()
	expect("a hot Babbage makes longer names than a cold one", letters_at.call(names_heard()) > letters_at.call(cold), true)
	await picture("words-hot")
	expect("the longest names still fit", main.get_global_rect().encloses(voice.other_names.get_global_rect()), true)
	var hot := names_heard()
	reach(voice.other_names)
	player.press(KEY_ENTER)
	await wait_for_names()
	expect("other names can be asked for", names_heard() == hot, false)
	await write_code(["def make_name("])
	expect("changing the code leaves the voice as it is", [voice.visible, voice.trouble.visible], [true, false])
	for step in 12:
		player.press(KEY_LEFT)
	voice.slider.value = 0.8
	await restart()
	await choose_level(SPEAKING)
	voice = level.voice_panel
	await wait_for_names()
	expect("the voice and its temperature survive a restart", [voice.is_visible_in_tree(), voice.reading.text,
		names_heard().size()], [true, "0.8", 12])


func check_babbage_speaking() -> void:
	expect("first words end the chapter", level.next_button.text, "End of chapter")
	player.click(player.center(level.next_button))
	await wait_for_ending()
	var ending := main.ending
	expect("the ending names chapter 3", ending.heading.text, "End of chapter 3")
	var first_words := ending.words.text
	expect("Babbage says five names", [ending.speech.names().size(), first_words],
		[5, ", ".join(ending.speech.names())])
	expect("the names appear letter by letter", ending.words.visible_characters < first_words.length(), true)
	expect("the speaker has a voice", [ending.figure.has_voice, ending.figure.knobs.size()], [true, 16])
	await create_timer(0.6).timeout
	expect("the names are said aloud", main.sounds.voice.stream in Sounds.letters, true)
	await picture("speaking-midway")
	await wait_until_said()
	expect("all of them can be read in the end", ending.words.visible_characters, first_words.length())
	var new_names := range(5).filter(func(place: int) -> bool: return ending.speech.is_new(place))
	expect("at least one is new", new_names.is_empty(), false)
	expect("new names are told apart from known ones", ending.origin.text.begins_with(
		"All of them are new" if new_names.size() == 5 else "Babbage trained on “"), true)
	expect("the speaker rests", ending.figure.loudness, 0.0)
	await create_timer(0.2).timeout
	expect("Babbage falls silent", main.sounds.voice.playing, false)
	await picture("ending-3")
	reach(ending.speak_button)
	player.press(KEY_ENTER)
	await wait_until_said()
	expect("it can speak again with other names", ending.words.text == first_words, false)
	var second_words := ending.words.text
	for extent: Vector2 in [Vector2(Main.SMALLEST_WINDOW)]:
		await resize_window(extent)
		expect("the ending fits the smallest window", [main.size,
			main.get_global_rect().encloses(ending.heading.get_global_rect()),
			main.get_global_rect().encloses(ending.map_button.get_global_rect())], [extent, true, true])
	await picture("ending-3-smallest")
	player.click(player.center(ending.map_button))
	await process_frame
	expect("Babbage’s voice is in the toolbox", parts_on_map()[-1], "Babbage’s voice")
	await resize_window(ROOMY_WINDOW)
	await choose_level(SPEAKING)
	player.click(player.center(level.next_button))
	await wait_for_ending()
	expect("seeing the scene again gives other names", main.ending.words.text in [first_words, second_words], false)

	main.campaign.reset_level(MODEL_THAT_SPEAKS)
	player.click(player.center(main.ending.map_button))
	await process_frame
	await choose_level(SPEAKING)
	var way_back := "Babbage speaks with your Name model. Solve 3.10 again to get it back."
	expect("without its model Babbage says which level brings it back", [level.voice_panel.trouble.text,
		level.voice_panel.controls.visible], [way_back, false])
	await run_code()
	expect("the loop can't run without the model either", [level.message.text, level.code.is_running(),
		level.reset.ask_button.disabled], [way_back, false, false])
	player.click(player.center(level.next_button))
	await process_frame
	await process_frame
	expect("the ending says so too", [main.ending.origin.text, main.ending.speak_button.visible,
		main.ending.words.visible], [way_back, false, false])
	await picture("ending-3-without-model")

	player.click(player.center(main.ending.map_button))
	await process_frame
	await choose_level(SPEAKING)
	expect("the warning is about the voice", level.reset.warning_label.text, LevelView.VOICE_RESET_WARNING)
	reach(level.reset.ask_button)
	player.press(KEY_ENTER)
	reach(level.reset.confirm_button)
	player.press(KEY_ENTER)
	await enter_level()
	expect("a reset takes the voice and the code back", [level.voice_panel.visible,
		main.campaign.is_solved(SPEAKING), level.code.editor.get_line(1), main.campaign.temperature(SPEAKING)],
		[false, false, "    last = [1, 1, 1]", 1.0])


func open_speaking() -> void:
	await open_with_trainer({
		"3-03.toml": FileAccess.get_file_as_string("res://levels/3-03.toml"),
		"3-10.toml": names_level("3-10.toml", "2.05", "2.35"),
		"3-12.toml": FileAccess.get_file_as_string("res://levels/3-12.toml"),
	})
	var trial := main.campaign.begin_code_trial(PICKING, "\n".join(RIGHT_PICKER)).trial
	while not trial.is_over():
		trial.advance()
	main.campaign.end_code_trial(PICKING, trial)
	main.map.refresh()
	await process_frame
	await choose_level(MODEL_THAT_SPEAKS)
	await resize_window(DESKTOP_WINDOW)
	await wire_name_model()
	player.click(player.center(level.training_panel.next_seed_button))
	type_into(level.training_panel.step_size, "2")
	type_into(level.training_panel.rounds, "150")
	player.click(player.center(level.run_button))
	await wait_for_training_to_end()
	expect("the model that speaks is trained", main.campaign.is_solved(MODEL_THAT_SPEAKS), true)
	player.click(player.center(level.next_button))
	await enter_level()
	await resize_window(ROOMY_WINDOW)


func names_heard() -> Array:
	var speech := level.voice_panel.speech
	var names := speech.names()
	var heard := []
	for place in names.size():
		for time in speech.times(place):
			heard.append(names[place])
	return heard


func wait_for_names() -> void:
	while level.voice_panel.is_processing():
		await process_frame
	await process_frame


func wait_for_ending() -> void:
	while not main.ending or main.ending.is_processing():
		await process_frame


func wait_until_said() -> void:
	await process_frame
	while main.ending.is_processing() or main.ending.speaking.is_valid():
		await process_frame


func grabber_of(slider: HSlider) -> Vector2:
	var track := slider.get_global_rect()
	var grabber := slider.get_theme_icon(&"grabber").get_width()
	return track.position + Vector2(grabber / 2.0 + slider.ratio * (track.size.x - grabber), track.size.y / 2)


func write_code(lines: Array[String]) -> void:
	var editor := level.code.editor
	editor.select_all()
	editor.insert_text_at_caret("\n".join(lines))
	await process_frame


func run_code() -> void:
	player.click(player.center(level.run_button))
	await wait_for_picks()


func wait_for_picks() -> void:
	while level.code.is_running():
		await process_frame
	await process_frame
	await process_frame


func marked_lines() -> Array:
	var editor := level.code.editor
	return range(editor.get_line_count()).filter(
		func(line: int) -> bool: return editor.get_line_background_color(line) == CodeEditor.MISTAKE_COLOR
	)


func places_read() -> Array:
	return Array(level.list_reader.shown_places())


func expect_places_to_fit_in_every_case() -> void:
	for case_index in level.level.visible_cases():
		reach(card(case_index))
		player.press(KEY_ENTER)
		await process_frame
		expect("no place is cut off in case %d" % (case_index + 1), places_cut_off(), [])


func places_cut_off() -> Array:
	var places := level.list_reader.places
	var cut_off := texts_cut_off(places)
	if not main.get_global_rect().encloses(places.get_global_rect()):
		cut_off.append("the whole list")
	return cut_off


func texts_cut_off(places: SymbolList) -> Array:
	var room := Rect2(Vector2.ZERO, places.size)
	var font := places.get_theme_font(&"font")
	var font_size := places.get_theme_font_size(&"font_size")
	var cut_off := []
	for place in places.texts.size():
		var shown := places.box_of(place)
		var text := places.texts[place]
		var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x
		if not room.encloses(shown) or width > shown.size.x:
			cut_off.append(text)
	return cut_off


func levels_from_error() -> Dictionary[String, String]:
	var texts: Dictionary[String, String] = {}
	for number in [3, 4, 5, 5]:
		var text := FileAccess.get_file_as_string("res://levels/1-0%d.toml" % number)
		texts["1-0%d.toml" % (texts.size() + 1)] = text.replace(
			"parts = []", 'parts = ["dial", "multiply", "add"]'
		)
	return texts


func levels_with_bundles() -> Dictionary[String, String]:
	var text := FileAccess.get_file_as_string("res://levels/1-06.toml")
	var supplied := text.replace('parts = ["total"]', 'parts = ["multiply", "add", "total"]')
	return {"1-01.toml": supplied, "1-02.toml": supplied}


func levels_with_challenge() -> Dictionary[String, String]:
	var texts: Dictionary[String, String] = {}
	for number in [5, 6, 7]:
		var file_name := "1-0%d.toml" % number
		texts[file_name] = FileAccess.get_file_as_string("res://levels/" + file_name)
	var challenge := "skip-1-05-and-1-06.toml"
	texts[challenge] = FileAccess.get_file_as_string("res://levels/" + challenge).replace(
		'parts = ["total"]', 'parts = ["multiply", "add", "total"]'
	)
	return texts


func levels_with_curves() -> Dictionary[String, String]:
	var texts: Dictionary[String, String] = {}
	for number in [1, 2, 2]:
		var text := FileAccess.get_file_as_string("res://levels/2-0%d.toml" % number)
		texts["1-0%d.toml" % (texts.size() + 1)] = text.replace(
			"parts = []", 'parts = ["dial", "multiply", "add"]'
		)
	return texts


func levels_with_slopes_challenge() -> Dictionary[String, String]:
	var texts: Dictionary[String, String] = {}
	for file_name: String in ["2-01.toml", "2-02.toml", "2-03.toml"]:
		texts[file_name] = FileAccess.get_file_as_string("res://levels/" + file_name)
	var challenge := "skip-2-01-and-2-02.toml"
	texts[challenge] = FileAccess.get_file_as_string("res://levels/" + challenge).replace(
		"parts = []",
		'parts = ["dial", "multiply", "add", "error", "average_error", "several_dials", "total", "dot", "neuron"]'
	)
	return texts


func levels_with_blame() -> Dictionary[String, String]:
	var texts: Dictionary[String, String] = {}
	for number in [3, 4, 5, 4]:
		var text := FileAccess.get_file_as_string("res://levels/2-0%d.toml" % number)
		texts["1-0%d.toml" % (texts.size() + 1)] = text.replace(
			"parts = []\nfewest_parts = 1", 'parts = ["dial", "multiply", "add"]\nfewest_parts = 1'
		)
	return texts


func levels_with_chain() -> Dictionary[String, String]:
	var chain := FileAccess.get_file_as_string("res://levels/2-06.toml").replace(
		'parts = ["total_backward"]',
		'parts = ["total_backward", "dial", "multiply", "add", "error", "average_error",'
		+ ' "several_dials", "total", "dot", "neuron", "nudge", "step", "add_backward", "error_backward"]'
	)
	return {
		"1-01.toml": FileAccess.get_file_as_string(LEVEL), "1-02.toml": chain, "1-03.toml": chain
	}


func levels_with_roads() -> Dictionary[String, String]:
	var roads := FileAccess.get_file_as_string("res://levels/2-07.toml").replace(
		"parts = []",
		'parts = ["dial", "multiply", "add", "error", "average_error", "several_dials", "total",'
		+ ' "dot", "neuron", "nudge", "step", "add_backward", "multiply_backward", "error_backward",'
		+ ' "total_backward", "neuron_backward"]'
	)
	return {"1-01.toml": roads, "1-02.toml": roads}


func levels_with_letters() -> Dictionary[String, String]:
	var text := FileAccess.get_file_as_string("res://levels/3-01.toml").replace(
		'parts = ["match", "bundle"]',
		'parts = ["match", "bundle", %s]' % PARTS_BEFORE_CHAPTER_3
	)
	return {
		"3-01.toml": text,
		"3-02.toml": text.replace("symbols = 3", "symbols = 27").replace('"b"', '"q"'),
	}


func levels_with_counts() -> Dictionary[String, String]:
	var text := FileAccess.get_file_as_string("res://levels/3-02.toml").replace(
		'parts = ["tally", "divide"]',
		'parts = ["tally", "divide", "letter_input", %s]' % PARTS_BEFORE_CHAPTER_3
	)
	return {"3-02.toml": text, "3-03.toml": text}


func levels_with_chance_challenges() -> Dictionary[String, String]:
	var texts: Dictionary[String, String] = {}
	for file_name: String in ["3-02.toml", "3-03.toml", "3-04.toml", "3-05.toml", "3-06.toml",
			"skip-3-02-and-3-03.toml"]:
		texts[file_name] = FileAccess.get_file_as_string("res://levels/" + file_name)
	var challenge := "skip-3-04-and-3-05.toml"
	texts[challenge] = FileAccess.get_file_as_string("res://levels/" + challenge).replace(
		'parts = ["log"]', 'parts = ["log", "letter_input", %s]' % PARTS_BEFORE_CHAPTER_3
	)
	return texts


func levels_with_surprise() -> Dictionary[String, String]:
	var parts := '"divide", "letter_input", "count_table", %s]' % PARTS_BEFORE_CHAPTER_3
	return {
		"3-04.toml": FileAccess.get_file_as_string("res://levels/3-04.toml").replace(
			'parts = ["log"]', 'parts = ["log", ' + parts
		),
		"3-05.toml": FileAccess.get_file_as_string("res://levels/3-05.toml").replace(
			"parts = []", "parts = [" + parts
		),
	}


func levels_with_scores() -> Dictionary[String, String]:
	var earlier := '"divide", "letter_input", "count_table", "surprise", "entropy_meter", %s' % PARTS_BEFORE_CHAPTER_3
	var blame := FileAccess.get_file_as_string("res://levels/3-08.toml").replace(
		'parts = ["subtract"]', 'parts = ["subtract", %s]' % earlier
	)
	return {
		"3-06.toml": FileAccess.get_file_as_string("res://levels/3-06.toml").replace(
			'parts = ["exp"]', 'parts = ["exp", %s]' % earlier
		),
		"3-07.toml": FileAccess.get_file_as_string("res://levels/3-07.toml").replace(
			"parts = []", "parts = [%s]" % earlier
		),
		"3-08.toml": blame,
		"3-09.toml": blame,
	}


func levels_with_code() -> Dictionary[String, String]:
	return {
		"3-03.toml": FileAccess.get_file_as_string("res://levels/3-03.toml"),
		"3-04.toml": FileAccess.get_file_as_string(LEVEL),
	}


func levels_with_loop() -> Dictionary[String, String]:
	return {
		"1-01.toml": FileAccess.get_file_as_string("res://levels/2-08.toml"),
		"1-02.toml": FileAccess.get_file_as_string(LEVEL),
	}


func list_lengths() -> Array:
	return board.wire_layer.wires.map(func(wire: WireLayer.Wire) -> int: return wire.list_length)


func overlapping_parts() -> int:
	var shown := board.parts.get_children()
	var count := 0
	for first in shown.size():
		for second in first:
			if shown[first].get_rect().intersects(shown[second].get_rect()):
				count += 1
	return count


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
	var first := text.replace('"multiply_backward"', '"multiply"')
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


func parts_on_map() -> Array:
	return main.map.part_names.get_children().map(func(shown: Label) -> String: return shown.text)


func cards_to_play_next() -> Array:
	return range(main.map.cards.size()).filter(
		func(index: int) -> bool: return main.map.cards[index].theme_type_variation == GameTheme.NEXT_CARD
	)


func covered_dots() -> Array:
	var counted := board.wire_layer.wires.filter(
		func(wire: WireLayer.Wire) -> bool: return wire.list_length > 0
	)
	return counted.filter(func(wire: WireLayer.Wire) -> bool:
		var frame := WireCounts.frame_on(wire.path, Vector2.ONE * WireCounts.HEIGHT)
		return range(2).any(func(end: int) -> bool:
			return frame.grow(Port.MARK_RADIUS).has_point(wire.path.get_point_position(end))
		)
	)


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
	root.size = ROOMY_WINDOW
	main.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	await process_frame
	await process_frame


func resize_window(extent: Vector2) -> void:
	root.size = extent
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
		await drag_wire(input_view(1 - output), part.input_ports[0])
		await drag_wire(input_view(2), part.input_ports[1])
		await drag_wire(part, output_view(output).input_ports[0])
	player.click(player.center(level.run_button))
	expect("the level is solved", main.campaign.is_solved(level.index), true)


func card(index: int) -> CaseCard:
	return level.cases.get_child(index)


func guesses() -> Array:
	return level.cases.get_children().map(
		func(shown: CaseCard) -> String: return shown.text.get_slice("guess ", 1)
	)


func type_setting(dial: DialView, text: String) -> void:
	reach(dial.dials[0].field)
	player.type(text)
	player.press(KEY_ENTER)


func type_dials(part: PartView, settings: Array[String]) -> void:
	for dial in settings.size():
		reach(part.dials[dial].field)
		player.type(settings[dial])
		player.press(KEY_ENTER)


func add_with_mouse(button_index: int) -> PartView:
	var count := board.parts.get_child_count()
	var button := board.toolbox.row_buttons[button_index]
	if button.visible:
		player.click(player.center(button))
	else:
		player.click(player.center(board.toolbox.more_button))
		reach(board.toolbox.drawer_buttons[button_index])
		player.press(KEY_ENTER)
	expect("clicking a part button adds a part", board.parts.get_child_count(), count + 1)
	return board.parts.get_child(count)


func input_view(index: int) -> NodeView:
	return board.inputs.get_child(index)


func output_view(index: int) -> NodeView:
	return board.outputs.get_child(index)


func drag_wire(source: NodeView, target: Port, slot := 0) -> void:
	var outlet := source.output_ports[slot]
	await scroll_to(outlet)
	if target == null:
		player.drag(player.center(outlet), player.center(board.surface) + Vector2(0, 200))
		return
	player.move_mouse(player.center(outlet))
	player.set_button(player.center(outlet), true)
	await drag_to_edge_until_shown(target)
	player.move_mouse(player.center(target), true)
	player.set_button(player.center(target), false)


func scroll_to(control: Control) -> void:
	await process_frame
	for turn in MOST_WHEEL_TURNS:
		if is_on_view(control):
			return
		var view := board_view()
		var away := way_to(control)
		if away.x:
			player.turn_wheel(view.get_center(),
				MOUSE_BUTTON_WHEEL_LEFT if away.x < 0 else MOUSE_BUTTON_WHEEL_RIGHT)
		else:
			player.turn_wheel(view.get_center(), MOUSE_BUTTON_WHEEL_UP if away.y < 0 else MOUSE_BUTTON_WHEEL_DOWN)
		await process_frame
	expect("the wheel brings %s into view" % control.accessibility_name, is_on_view(control), true)


func scroll_page_to(control: Control) -> void:
	for turn in MOST_WHEEL_TURNS:
		if level.work.get_global_rect().encloses(control.get_global_rect()):
			return
		player.turn_wheel(player.center(board.scroll), MOUSE_BUTTON_WHEEL_DOWN)
		await process_frame
	expect("the wheel brings the end of the page into view", false, true)


func drag_to_edge_until_shown(target: Control) -> void:
	var started := Time.get_ticks_msec()
	while not is_on_view(target) and Time.get_ticks_msec() - started < LONGEST_DRAG_IN_MILLISECONDS:
		var view := board_view()
		player.move_mouse(view.get_center() + way_to(target) * (view.size / 2 - Vector2(4, 4)), true)
		await process_frame
	expect("dragging to the edge brings %s into view" % target.accessibility_name, is_on_view(target), true)


func way_to(control: Control) -> Vector2:
	var view := board_view()
	var place := control.get_global_rect()
	return Vector2(
		side_of(place.position.x, place.end.x, view.position.x, view.end.x),
		side_of(place.position.y, place.end.y, view.position.y, view.end.y)
	)


func side_of(start: float, end: float, view_start: float, view_end: float) -> float:
	if start < view_start:
		return -1
	return 1 if end > view_end else 0


func is_on_view(control: Control) -> bool:
	return board_view().encloses(control.get_global_rect())


func board_view() -> Rect2:
	return board.scroll.get_global_rect().intersection(level.work.get_global_rect())


func key_wire(source: NodeView, target: Port, slot := 0) -> void:
	reach(source.output_ports[slot])
	player.press(KEY_ENTER)
	reach(target)
	player.press(KEY_ENTER)


func reach(control: Control) -> void:
	var shown_text: String = control.text if control is Button else ""
	expect("Tab reaches %s %s" % [control.accessibility_name, shown_text], player.tab_to(control), true)


func expect(what: String, actual: Variant, expected: Variant) -> void:
	if actual != expected:
		failures += 1
		printerr("Game check failed: %s. Expected %s, got %s." % [what, expected, actual])
