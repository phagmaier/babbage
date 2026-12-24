class_name Toolbox
extends HBoxContainer

signal part_chosen(kind: String, hide_focus: bool)

const MOST_ROWS := 2

var row_buttons: Array[Button] = []
var drawer_buttons: Array[Button] = []
var count_in_rows := 0

@onready var rows: HFlowContainer = %PartRows
@onready var more_button: Button = %MoreParts
@onready var drawer: ScrollContainer = %Drawer
@onready var drawer_rows: HFlowContainer = %DrawerRows


func _ready() -> void:
	rows.resized.connect(share_out)
	more_button.toggled.connect(show_drawer)
	drawer_rows.minimum_size_changed.connect(fit_drawer)
	drawer.get_parent_control().resized.connect(fit_drawer)
	get_viewport().gui_focus_changed.connect(close_when_left)


func offer(kinds: PackedStringArray) -> void:
	for kind in kinds:
		row_buttons.append(add_button(kind, rows))
		drawer_buttons.append(add_button(kind, drawer_rows))
	rows.move_child(more_button, -1)
	share_out()


func add_button(kind: String, place: HFlowContainer) -> Button:
	var button := Button.new()
	button.text = Board.part_title(kind)
	button.accessibility_name = "Add a part"
	button.pressed.connect(func() -> void: part_chosen.emit(kind, not button.has_focus(true)))
	place.add_child(button)
	return button


func share_out() -> void:
	close_drawer()
	count_in_rows = how_many_fit()
	more_button.visible = count_in_rows < row_buttons.size()
	for index in row_buttons.size():
		row_buttons[index].visible = index < count_in_rows
		row_buttons[index].queue_accessibility_update()
		drawer_buttons[index].visible = index >= count_in_rows


func how_many_fit() -> int:
	if rows_needed(row_buttons) <= MOST_ROWS:
		return row_buttons.size()
	for count in range(row_buttons.size() - 1, 0, -1):
		var shown := row_buttons.slice(0, count)
		shown.append(more_button)
		if rows_needed(shown) <= MOST_ROWS:
			return count
	return 0


func rows_needed(buttons: Array[Button]) -> int:
	var gap := rows.get_theme_constant(&"h_separation")
	var count := 1
	var used := 0.0
	for button in buttons:
		var width := button.get_combined_minimum_size().x
		if used > 0 and used + width > rows.size.x:
			count += 1
			used = 0
		used += width + gap
	return count


func show_drawer(is_open: bool) -> void:
	if not is_open:
		more_button.focus_next = NodePath()
		drawer.hide()
		drawer.queue_accessibility_update()
		return
	put_drawer_in_tab_order()
	drawer.show()
	fit_drawer()
	drawer_buttons[count_in_rows].grab_focus(not more_button.has_focus(true))


func put_drawer_in_tab_order() -> void:
	var first := drawer_buttons[count_in_rows]
	var last := drawer_buttons[-1]
	last.focus_next = last.get_path_to(more_button.find_next_valid_focus())
	more_button.focus_next = more_button.get_path_to(first)
	for button in drawer_buttons:
		button.focus_previous = NodePath()
	first.focus_previous = first.get_path_to(more_button)


func fit_drawer() -> void:
	var edges := drawer.get_theme_stylebox(&"panel").get_minimum_size().y
	var wanted := drawer_rows.get_combined_minimum_size().y + edges
	drawer.offset_bottom = minf(wanted, drawer.get_parent_control().size.y)


func close_drawer() -> void:
	var focused := get_viewport().gui_get_focus_owner()
	if focused and has_in_drawer(focused):
		more_button.grab_focus(not focused.has_focus(true))
	more_button.button_pressed = false


func close_when_left(focused: Control) -> void:
	if drawer.visible and focused != more_button and not has_in_drawer(focused):
		close_drawer()


func has_in_drawer(control: Control) -> bool:
	return drawer.is_ancestor_of(control)


func focus_first(hide_focus: bool) -> void:
	row_buttons[0].grab_focus(hide_focus)


func _unhandled_key_input(event: InputEvent) -> void:
	if drawer.visible and event.is_action_pressed(&"ui_cancel"):
		get_viewport().set_input_as_handled()
		close_drawer()
