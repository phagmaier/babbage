class_name Port
extends Control

signal chosen(port: Port, by_mouse: bool)
signal removal_requested(port: Port)

const EXTENT := 30.0
const MARK_RADIUS := 8.0
const RIM_WIDTH := 3.0
const EMPHASIS := 1.3

var node_id: int
var slot: int
var is_output: bool
var title: String
var is_active := false
var is_blame := false
var is_picked := false
var invites_wire := false
var is_hovered := false


static func create(for_node: int, for_slot: int, output: bool, port_title: String) -> Port:
	var port := Port.new()
	port.node_id = for_node
	port.slot = for_slot
	port.is_output = output
	port.title = port_title
	port.accessibility_name = port_title
	port.custom_minimum_size = Vector2(EXTENT, EXTENT)
	port.size = port.custom_minimum_size
	port.focus_mode = Control.FOCUS_ALL
	port.mouse_default_cursor_shape = Control.CURSOR_CROSS
	return port


func show_state(active: bool, blame: bool, picked: bool, invites: bool) -> void:
	is_active = active
	is_blame = blame
	is_picked = picked
	invites_wire = invites
	queue_redraw()


func center_in(surface: Control) -> Vector2:
	var to_surface := surface.get_global_transform().affine_inverse() * get_global_transform()
	return to_surface * (size / 2)


func responses() -> Dictionary[AccessibilityServer.AccessibilityAction, Callable]:
	return {AccessibilityServer.ACTION_CLICK: be_chosen}


func be_chosen(_request: Variant) -> void:
	chosen.emit(self, false)


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		accept_event()
		chosen.emit(self, true)
	elif event.is_action_pressed(&"ui_accept"):
		accept_event()
		chosen.emit(self, false)
	elif event is InputEventKey and event.pressed and event.keycode in [KEY_DELETE, KEY_BACKSPACE]:
		accept_event()
		removal_requested.emit(self)


func _notification(what: int) -> void:
	ScreenReader.report_part_in_view(self, what)
	match what:
		NOTIFICATION_MOUSE_ENTER:
			is_hovered = true
			queue_redraw()
		NOTIFICATION_MOUSE_EXIT:
			is_hovered = false
			queue_redraw()
		NOTIFICATION_FOCUS_ENTER, NOTIFICATION_FOCUS_EXIT:
			queue_redraw()
		NOTIFICATION_ACCESSIBILITY_UPDATE:
			ScreenReader.list_as(self, AccessibilityServer.ROLE_BUTTON)
			ScreenReader.offer_responses(self)


func _draw() -> void:
	var color := Palette.signal_color(is_blame) if is_active else Palette.MUTED
	var radius := MARK_RADIUS * (EMPHASIS if is_hovered or is_picked else 1.0)
	if invites_wire:
		draw_circle(size / 2, radius + 4, Color(Palette.TEXT, 0.22), true, -1, true)
	draw_mark(radius, color)
	if not is_output:
		draw_mark(radius - RIM_WIDTH, Palette.INK)
	if has_focus(true):
		draw_circle(size / 2, EXTENT / 2, Palette.TEXT, false, 2, true)


func draw_mark(radius: float, color: Color) -> void:
	if is_blame:
		draw_colored_polygon(Shapes.diamond(size / 2, radius * 1.25), color)
	else:
		draw_circle(size / 2, radius, color, true, -1, true)
