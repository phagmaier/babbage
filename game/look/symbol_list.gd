class_name SymbolList
extends Control

signal place_chosen(place: int)

const NO_PLACE := -1
const STEPS: Dictionary[StringName, int] = {&"ui_left": -1, &"ui_right": 1}
const ROW_STEPS: Dictionary[StringName, int] = {
	&"ui_up": -1, &"ui_down": 1, &"ui_page_up": -4, &"ui_page_down": 4
}

var columns := 1
var texts := PackedStringArray()
var shades := PackedColorArray()
var marked := NO_PLACE
var elements: Array[RID] = []


func _init() -> void:
	theme_type_variation = GameTheme.SYMBOL_LIST
	focus_mode = Control.FOCUS_ALL


func set_columns(count: int) -> void:
	columns = count
	refresh()


func show_texts(new_texts: PackedStringArray) -> void:
	if new_texts == texts:
		return
	texts = new_texts
	shades.resize(texts.size())
	shades.fill(Color.TRANSPARENT)
	if marked >= texts.size():
		marked = NO_PLACE
	forget_spare_elements()
	refresh()


func forget_spare_elements() -> void:
	while elements.size() > texts.size():
		var spare: RID = elements.pop_back()
		if AccessibilityServer.has_element(spare):
			AccessibilityServer.free_element(spare)


func shade(place: int, color: Color) -> void:
	shades[place] = color
	queue_redraw()


func mark(place: int) -> void:
	marked = place
	refresh()


func choose(place: int) -> void:
	mark(place)
	place_chosen.emit(place)


func refresh() -> void:
	update_minimum_size()
	queue_redraw()
	queue_accessibility_update()


func room_across() -> float:
	return size.x - get_theme_stylebox(&"panel").get_minimum_size().x


func cell_size() -> Vector2:
	var gap := get_theme_constant(&"h_separation")
	var text_width := maxi(floori((room_across() - gap * columns) / columns), 0)
	return Vector2(text_width + gap, text_height() + get_theme_constant(&"v_separation"))


func text_height() -> float:
	return get_theme_font(&"font").get_height(get_theme_font_size(&"font_size"))


func rows() -> int:
	return ceili(texts.size() / float(columns))


func first_box() -> Rect2:
	return Rect2(get_theme_stylebox(&"panel").get_offset(), cell_size())


func box_of(place: int, first := first_box()) -> Rect2:
	@warning_ignore("integer_division")
	var from_first := Vector2(place % columns, place / columns)
	return Rect2(first.position + from_first * first.size, first.size)


func place_at(point: Vector2) -> int:
	var first := first_box()
	for place in texts.size():
		if box_of(place, first).has_point(point):
			return place
	return NO_PLACE


func _get_minimum_size() -> Vector2:
	return Vector2(0, rows() * cell_size().y + get_theme_stylebox(&"panel").get_minimum_size().y)


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		if event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
			var place := place_at(event.position)
			if place != NO_PLACE:
				choose(place)
	elif event is InputEventKey and event.pressed and texts:
		respond_to_key(event)


func respond_to_key(event: InputEventKey) -> void:
	for action in STEPS:
		if event.is_action_pressed(action, true):
			accept_event()
			choose(clampi(marked + STEPS[action], 0, texts.size() - 1))
			return
	for action in ROW_STEPS:
		if event.is_action_pressed(action, true):
			step_rows(ROW_STEPS[action])
			return
	if event.unicode:
		jump_to(String.chr(event.unicode))


func step_rows(count: int) -> void:
	for step in range(count, 0, -signi(count)):
		var place := marked + step * columns
		if place >= 0 and place < texts.size():
			accept_event()
			choose(place)
			return


func jump_to(letter: String) -> void:
	for step in range(1, texts.size() + 1):
		var place := (marked + step) % texts.size()
		if texts[place].to_lower().begins_with(letter.to_lower()):
			accept_event()
			choose(place)
			return


func responses() -> Dictionary[AccessibilityServer.AccessibilityAction, Callable]:
	return {AccessibilityServer.ACTION_CLICK: choose, AccessibilityServer.ACTION_FOCUS: go_to}


func go_to(place: int) -> void:
	grab_focus()
	choose(place)


func _get_focused_accessibility_element() -> RID:
	if marked < 0 or marked >= elements.size():
		return get_accessibility_element()
	return elements[marked]


func _notification(what: int) -> void:
	match what:
		NOTIFICATION_FOCUS_ENTER, NOTIFICATION_FOCUS_EXIT:
			queue_redraw()
		NOTIFICATION_RESIZED, NOTIFICATION_THEME_CHANGED:
			refresh()
		NOTIFICATION_ACCESSIBILITY_UPDATE:
			list_places()


func list_places() -> void:
	ScreenReader.list_as(self, AccessibilityServer.ROLE_LIST_BOX)
	AccessibilityServer.update_set_list_item_count(get_accessibility_element(), texts.size())
	elements.resize(texts.size())
	var first := first_box()
	for place in texts.size():
		if not AccessibilityServer.has_element(elements[place]):
			elements[place] = AccessibilityServer.create_sub_element(
				get_accessibility_element(), AccessibilityServer.ROLE_LIST_BOX_OPTION
			)
		list_place(place, box_of(place, first))


func list_place(place: int, box: Rect2) -> void:
	var element := elements[place]
	AccessibilityServer.update_set_name(element, texts[place])
	AccessibilityServer.update_set_bounds(element, box)
	AccessibilityServer.update_set_list_item_index(element, place)
	AccessibilityServer.update_set_list_item_selected(element, place == marked)
	for action in responses():
		AccessibilityServer.update_add_action(
			element, action, func(_request: Variant) -> void: ScreenReader.use(self, action, place)
		)


func _draw() -> void:
	draw_style_box(get_theme_stylebox(&"panel"), Rect2(Vector2.ZERO, size))
	var first := first_box()
	for row in range(1, rows()):
		var start := box_of(row * columns, first).position
		draw_line(start, start + Vector2(room_across(), 0), get_theme_color(&"line"))
	var is_outlined := has_focus(true)
	if is_outlined and marked != NO_PLACE:
		draw_style_box(get_theme_stylebox(&"marked"), box_of(marked, first))
	for place in texts.size():
		draw_rect(box_of(place, first), shades[place])
	draw_texts(first)
	if is_outlined:
		draw_style_box(get_theme_stylebox(&"focus"), Rect2(Vector2.ZERO, size))


func draw_texts(first: Rect2) -> void:
	var font := get_theme_font(&"font")
	var font_size := get_theme_font_size(&"font_size")
	var color := get_theme_color(&"font_color")
	var margin := Vector2(get_theme_constant(&"h_separation"), get_theme_constant(&"v_separation")) / 2
	for place in texts.size():
		var line := TextLine.new()
		line.add_string(texts[place], font, font_size)
		line.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		line.width = first.size.x - margin.x
		line.draw(get_canvas_item(), box_of(place, first).position + margin, color)
