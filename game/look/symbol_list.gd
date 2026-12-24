class_name SymbolList
extends ItemList


func _ready() -> void:
	resized.connect(fit_columns)
	gui_input.connect(step_across_rows)


func _notification(what: int) -> void:
	if what == NOTIFICATION_ACCESSIBILITY_UPDATE:
		ScreenReader.list_all_inside(self)


func set_columns(count: int) -> void:
	max_columns = count
	fit_columns()


func fit_columns() -> void:
	var gaps := get_theme_constant(&"h_separation") * max_columns
	fixed_column_width = maxi(floori((room_across() - gaps) / max_columns), 0)


func room_across() -> float:
	return size.x - get_theme_stylebox(&"panel").get_minimum_size().x


func step_across_rows(event: InputEvent) -> void:
	var step := 0
	if event.is_action_pressed(&"ui_right", true):
		step = 1
	elif event.is_action_pressed(&"ui_left", true):
		step = -1
	if step == 0:
		return
	accept_event()
	var chosen := clampi(selected_place() + step, 0, item_count - 1)
	select(chosen)
	item_selected.emit(chosen)


func selected_place() -> int:
	var selected := get_selected_items()
	return selected[0] if selected else -1


func show_texts(new_texts: PackedStringArray) -> void:
	if new_texts == shown_texts():
		return
	var selected := selected_place()
	clear()
	for text in new_texts:
		set_item_tooltip_enabled(add_item(text), false)
	if selected >= 0 and selected < new_texts.size():
		select(selected)


func shown_texts() -> PackedStringArray:
	var texts := PackedStringArray()
	for place in item_count:
		texts.append(get_item_text(place))
	return texts
