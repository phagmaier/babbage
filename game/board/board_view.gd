class_name BoardView
extends VBoxContainer

signal changed
signal settled

const END_EDGE := 16.0
const DROP_REACH := 30.0
const CLICK_WOBBLE := 6.0
const NOWHERE := Vector2.INF
const FIRST_PART_TOP := 56.0
const PARTS_PER_COLUMN := 3
const COLUMN_SHIFT := 28.0
const ROW_SHIFT := 124.0
const PLACES_TO_TRY := 24
const NO_PICK_MESSAGE := "Take a wire from a filled dot first, then choose this one."
const HELP_START := "Tab reaches every part and dot."
const HELP_PART := "Arrow keys move this part. Delete removes it."
const HELP_KNOB := "Drag or use arrow keys. Shift is finer, Page keys are faster."
const HELP_FIELD := "Type a number and press Enter."
const HELP_OUTPUT := "Press Enter to take a wire from here."
const HELP_PICKED := "Go to a hollow dot and press Enter. Escape cancels."
const HELP_CONNECT := "Press Enter to connect here. Escape cancels."
const HELP_WIRED := "Press Enter or Delete to remove this wire."
const HELP_UNWIRED := "Take a wire from a filled dot, then come back here."

var board: Board
var views: Dictionary[int, NodeView] = {}
var picked: Port
var loose_end := NOWHERE
var drag_start := NOWHERE

@onready var part_buttons: HBoxContainer = %PartButtons
@onready var surface: Control = %Surface
@onready var wire_layer: WireLayer = %Wires
@onready var empty_hint: Label = %EmptyHint
@onready var inputs: Control = %Inputs
@onready var parts: Control = %Parts
@onready var outputs: Control = %Outputs
@onready var status: Label = %Status
@onready var help: Label = %Help


func _ready() -> void:
	surface.resized.connect(arrange)
	wire_layer.wire_chosen.connect(unplug)
	wire_layer.background_pressed.connect(drop_wire)
	get_viewport().gui_focus_changed.connect(follow_focus)
	help.text = HELP_START


func open(
	level: Level, kinds: PackedStringArray, restored: Board, places: PackedVector2Array
) -> void:
	board = restored
	for kind in kinds:
		offer_part(kind)
	add_ends(board.input_nodes(), level.input_names(), NodeView.create_input, inputs)
	add_ends(board.output_nodes(), level.output_names(), NodeView.create_output, outputs)
	var nodes := board.part_nodes()
	for index in nodes.size():
		adopt_part(nodes[index]).home = places[index]
	arrange()


func add_ends(
	nodes: PackedInt32Array, titles: PackedStringArray, create: Callable, layer: Control
) -> void:
	for index in nodes.size():
		adopt(create.call(nodes[index], titles[index]), layer)


func offer_part(kind: String) -> void:
	var button := Button.new()
	button.text = Board.part_title(kind)
	button.accessibility_name = "Add a part: %s" % button.text
	button.pressed.connect(func() -> void: add_part(kind, not button.has_focus(true)))
	part_buttons.add_child(button)


func add_part(kind: String, hide_focus: bool) -> void:
	var id := board.add_part(kind)
	if id == Board.NOTHING:
		return
	var place := free_place()
	var part := adopt_part(id)
	part.place(place)
	part.grab_focus(hide_focus)
	accept_change()


func adopt_part(id: int) -> PartView:
	var part := create_part(id)
	adopt(part, parts)
	part.grabbed.connect(func(_part: PartView) -> void: drop_wire())
	part.moved.connect(func(_part: PartView) -> void: refresh_wires())
	part.settled.connect(func(_part: PartView) -> void: settled.emit())
	part.removal_requested.connect(remove_part)
	return part


func create_part(id: int) -> PartView:
	if not board.is_dial(id):
		return PartView.create(id, board.title_of(id), board.input_count(id))
	var dial := DialView.create_dial(id, board.title_of(id))
	dial.turned.connect(turn_dial)
	dial.typed.connect(type_dial)
	return dial


func turn_dial(dial: DialView, towards: float) -> void:
	board.turn_dial(dial.node_id, towards)
	show_change()


func type_dial(dial: DialView, text: String) -> void:
	var refusal := board.type_dial(dial.node_id, text)
	if refusal:
		say(refusal)
	else:
		accept_change()


func places() -> PackedVector2Array:
	var homes := PackedVector2Array()
	for id in board.part_nodes():
		homes.append((views[id] as PartView).home)
	return homes


func remove_part(part: PartView) -> void:
	var focused := get_viewport().gui_get_focus_owner()
	var hide_focus := focused == null or not focused.has_focus(true)
	if picked and picked.node_id == part.node_id:
		drop_wire()
	board.remove_part(part.node_id)
	views.erase(part.node_id)
	parts.remove_child(part)
	part.queue_free()
	accept_change()
	(part_buttons.get_child(0) as Button).grab_focus(hide_focus)


func plug(target: Port) -> void:
	var refusal := board.add_wire(picked.node_id, target.node_id, target.slot)
	drop_wire()
	if refusal:
		say(refusal)
	else:
		accept_change()


func unplug(target: Port) -> void:
	board.remove_wire(target.node_id, target.slot)
	accept_change()


func adopt(view: NodeView, layer: Control) -> void:
	views[view.node_id] = view
	layer.add_child(view)
	for port in view.ports():
		port.chosen.connect(choose)
		port.removal_requested.connect(clear_port)


func choose(port: Port, by_mouse: bool) -> void:
	if port.is_output:
		if picked == port:
			drop_wire()
		else:
			pick(port, by_mouse)
	elif picked:
		plug(port)
	elif is_wired(port):
		unplug(port)
	else:
		say(NO_PICK_MESSAGE)
	refresh_help()


func clear_port(port: Port) -> void:
	if not port.is_output and is_wired(port):
		unplug(port)
		refresh_help()


func pick(port: Port, by_mouse: bool) -> void:
	picked = port
	loose_end = port.center_in(surface) if by_mouse else NOWHERE
	drag_start = loose_end
	refresh()


func drop_wire() -> void:
	picked = null
	loose_end = NOWHERE
	drag_start = NOWHERE
	refresh()


func finish_drag(at: Vector2) -> void:
	var was_click := at.distance_to(drag_start) < CLICK_WOBBLE + Port.MARK_RADIUS
	drag_start = NOWHERE
	if was_click:
		return
	var target := input_port_near(at)
	if target:
		plug(target)
	else:
		drop_wire()


func input_port_near(at: Vector2) -> Port:
	var nearest: Port = null
	var shortest := DROP_REACH
	for view: NodeView in views.values():
		for port in view.input_ports:
			var away := port.center_in(surface).distance_to(at)
			if away < shortest:
				shortest = away
				nearest = port
	return nearest


func _input(event: InputEvent) -> void:
	if not picked:
		return
	if event is InputEventMouseMotion:
		loose_end = (surface.make_input_local(event) as InputEventMouseMotion).position
		refresh_wires()
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if not event.pressed and drag_start.is_finite():
			finish_drag((surface.make_input_local(event) as InputEventMouseButton).position)
	elif event.is_action_pressed(&"ui_cancel"):
		get_viewport().set_input_as_handled()
		drop_wire()
		refresh_help()


func follow_focus(control: Control) -> void:
	if picked and control is Port and control.has_focus(true):
		loose_end = control.center_in(surface) if not control.is_output else NOWHERE
		refresh_wires()
	refresh_help()


func accept_change() -> void:
	show_change()
	settled.emit()


func show_change() -> void:
	say("")
	refresh()
	changed.emit()


func say(message: String) -> void:
	status.text = message


func is_wired(port: Port) -> bool:
	return board.wire_source(port.node_id, port.slot) != Board.NOTHING


func refresh() -> void:
	empty_hint.visible = parts.get_child_count() == 0
	for view: NodeView in views.values():
		var id := view.node_id
		var is_known := board.has_value(id)
		var is_blame := board.carries_blame(id)
		view.show_value(board.value_text(id), is_known, is_blame)
		if view is DialView:
			view.show_setting(board.setting_of(id), board.value_text(id))
		if view.output_port:
			view.output_port.show_state(is_known, is_blame, view.output_port == picked, false)
		for port in view.input_ports:
			var source := board.wire_source(id, port.slot)
			var wired := source != Board.NOTHING
			port.show_state(wired, wired and board.carries_blame(source), false, picked != null)
	refresh_wires()


func refresh_wires() -> void:
	var wires: Array[WireLayer.Wire] = []
	for view: NodeView in views.values():
		for port in view.input_ports:
			var source := board.wire_source(port.node_id, port.slot)
			if source != Board.NOTHING:
				wires.append(wire_from(views[source].output_port, port.center_in(surface), port))
	var draft: WireLayer.Wire = null
	if picked and loose_end.is_finite():
		draft = wire_from(picked, loose_end, null)
	wire_layer.show_wires(wires, draft)


func wire_from(source: Port, to: Vector2, target: Port) -> WireLayer.Wire:
	return WireLayer.create_wire(
		source.center_in(surface),
		to,
		target,
		board.carries_blame(source.node_id),
		board.has_value(source.node_id)
	)


func refresh_help() -> void:
	help.text = help_for(get_viewport().gui_get_focus_owner())


func help_for(control: Control) -> String:
	if control == null or not control.has_focus(true):
		return HELP_START
	if control is PartView:
		return HELP_PART
	if control is DialKnob:
		return HELP_KNOB
	if control is LineEdit:
		return HELP_FIELD
	if control is not Port:
		return HELP_START
	var port: Port = control
	if port.is_output:
		return HELP_PICKED if picked else HELP_OUTPUT
	if picked:
		return HELP_CONNECT
	return HELP_WIRED if is_wired(port) else HELP_UNWIRED


func arrange() -> void:
	spread(inputs, END_EDGE)
	spread(outputs, surface.size.x - END_EDGE - NodeView.END_EXTENT.x)
	for part: PartView in parts.get_children():
		part.fit_to_board()
	refresh()


func spread(layer: Control, left: float) -> void:
	var count := layer.get_child_count()
	for index in count:
		var view: NodeView = layer.get_child(index)
		view.position = Vector2(left, surface.size.y * (index + 0.5) / count - view.size.y / 2)


func free_place() -> Vector2:
	var middle := surface.size.x / 2 - PartView.EXTENT.x / 2
	var place := Vector2.ZERO
	for attempt in PLACES_TO_TRY:
		@warning_ignore("integer_division")
		var column := attempt / PARTS_PER_COLUMN
		var row := attempt % PARTS_PER_COLUMN
		place = Vector2(middle + column * COLUMN_SHIFT, FIRST_PART_TOP + row * ROW_SHIFT)
		if not parts.get_children().any(func(part: PartView) -> bool: return covers(part, place)):
			break
	return place


func covers(part: PartView, place: Vector2) -> bool:
	var apart := (part.position - place).abs()
	return apart.x < COLUMN_SHIFT and apart.y < PartView.EXTENT.y
