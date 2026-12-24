extends SceneTree

const SAVE := "BABBAGE_SAVE"
const PICTURE_FOLDER := "BABBAGE_PICTURES"
const HALVES := 2
const SPEED := 8.0
const SECONDS_OF_TRAINING := 6.0
const SECONDS_OF_ENDING := 30.0
const SHARE_OF_PAGE_TO_SCROLL := 0.85

var main: Main
var window_name: String
var folder: String
var picture_count := 0
var problems: Array[String] = []


func _initialize() -> void:
	var chosen := OS.get_cmdline_user_args()
	window_name = chosen[0]
	folder = OS.get_environment(PICTURE_FOLDER).path_join(window_name)
	DirAccess.make_dir_recursive_absolute(folder)
	await open_game()
	await visit_half(int(chosen[1]))
	for problem in problems:
		printerr("%s, %s" % [window_name, problem])
	print("Tour of %s: %d pictures, %d problems" % [window_name, picture_count, problems.size()])
	main.queue_free()
	await process_frame
	quit(mini(problems.size(), 1))


func open_game() -> void:
	main = load("res://main.tscn").instantiate()
	main.save_path = OS.get_environment(SAVE)
	root.add_child(main)
	await settle()
	var sides := window_name.split_floats("x")
	root.size = Vector2(sides[0], sides[1])
	main.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	Engine.time_scale = SPEED
	await settle()


func visit_half(half: int) -> void:
	if half == 0:
		await visit_map()
	for index in main.campaign.level_count():
		if index % HALVES == half:
			await visit_level(index)
			if not main.campaign.level(index).ending().is_empty():
				await visit_ending(index)


func visit_map() -> void:
	var bar := main.map.get_v_scroll_bar()
	var page := 1
	while true:
		await look("map-%d" % page)
		if main.map.scroll_vertical + bar.page >= bar.max_value - 1:
			return
		main.map.scroll_vertical += int(bar.page * SHARE_OF_PAGE_TO_SCROLL)
		page += 1


func visit_level(index: int) -> void:
	main.open_level(index)
	var level := main.level
	var heading := main.campaign.heading(index).validate_filename().replace(" ", "-")
	var title := "%02d-%s" % [index + 1, heading]
	await look(title + "-opened")
	for hint in level.level.hints().size():
		level.show_next_hint()
		await settle()
	level.run()
	if level.level.has_training():
		await create_timer(SECONDS_OF_TRAINING).timeout
		await look(title + "-training")
		level.stop_training()
	while level.code.is_running():
		await process_frame
	await settle()
	for page: ScrollView in [level.work, level.brief]:
		page.scroll_vertical = int(page.get_v_scroll_bar().max_value)
	await look(title + "-tested")


func visit_ending(index: int) -> void:
	main.show_ending(index)
	await create_timer(SECONDS_OF_ENDING).timeout
	await look("ending-%d" % main.campaign.chapter(index))


func settle() -> void:
	for frame in 3:
		await process_frame


func look(title: String) -> void:
	await settle()
	await RenderingServer.frame_post_draw
	var picture := root.get_texture().get_image()
	picture.save_png(folder.path_join(title + ".png"))
	picture_count += 1
	var found: Array[String] = []
	if "%dx%d" % [picture.get_width(), picture.get_height()] != window_name:
		found.append("the picture is %s" % picture.get_size())
	found.append_array(texts_that_do_not_fit())
	found.append_array(parts_that_touch())
	for problem in found:
		problems.append("%s: %s" % [title, problem])


func texts_that_do_not_fit() -> Array[String]:
	var found: Array[String] = []
	var texts := texts_in_view()
	var inks: Array[Rect2] = []
	for shown in texts:
		var ink := ink_of(shown)
		if not has_room(shown):
			found.append("“%s” has no room" % shown.text)
		if is_out_of_reach(shown, ink):
			found.append("“%s” is cut off" % shown.text)
		inks.append(part_in_view(shown, ink).grow(-1))
	for first in texts.size():
		for second in range(first + 1, texts.size()):
			if touch(inks[first], inks[second]) and not texts[first].is_ancestor_of(texts[second]):
				found.append("“%s” overlaps “%s”" % [texts[first].text, texts[second].text])
	return found


func parts_that_touch() -> Array[String]:
	var found: Array[String] = []
	if not main.level or not main.level.board_view.is_visible_in_tree():
		return found
	var parts := main.level.board_view.parts.get_children()
	for first in parts.size():
		for second in range(first + 1, parts.size()):
			if touch(parts[first].get_rect(), parts[second].get_rect()):
				found.append("%s covers %s" % [
					parts[second].title_label.text, parts[first].title_label.text
				])
	return found


func texts_in_view() -> Array[Control]:
	var texts: Array[Control] = []
	for shown: Control in main.find_children("*", "Control", true, false):
		if (shown is Label or shown is Button or shown is LineEdit) and shown.is_visible_in_tree():
			if shown.text:
				texts.append(shown)
	return texts


func touch(first: Rect2, second: Rect2) -> bool:
	return first.has_area() and second.has_area() and first.intersects(second)


func ink_of(shown: Control) -> Rect2:
	if shown is not Label:
		return shown.get_global_rect()
	var ink := Rect2()
	for character in shown.text.length():
		var bounds: Rect2 = shown.get_character_bounds(character)
		if bounds.has_area():
			ink = ink.merge(bounds) if ink.has_area() else bounds
	return shown.get_global_transform() * ink


func has_room(shown: Control) -> bool:
	if shown is Label:
		var may_be_trimmed: bool = (
			shown.clip_text or shown.text_overrun_behavior != TextServer.OVERRUN_NO_TRIMMING
		)
		return shown.get_visible_line_count() == shown.get_line_count() and not (
			may_be_trimmed and extent_of(shown, -1).x > shown.size.x + 1
		)
	var inside := shown.size - shown.get_theme_stylebox(&"normal").get_minimum_size()
	var is_wrapped: bool = shown is Button and shown.autowrap_mode != TextServer.AUTOWRAP_OFF
	var needed := extent_of(shown, inside.x if is_wrapped else -1.0)
	return needed.x <= inside.x + 1 and needed.y <= inside.y + 1


func extent_of(shown: Control, widest: float) -> Vector2:
	return shown.get_theme_font(&"font").get_multiline_string_size(
		shown.text, HORIZONTAL_ALIGNMENT_LEFT, widest, shown.get_theme_font_size(&"font_size")
	)


func is_out_of_reach(shown: Control, ink: Rect2) -> bool:
	for frame in frames_around(shown):
		var view := frame.get_global_rect()
		var beyond := Rect2(view).grow(1)
		if frame is ScrollContainer:
			if frame.horizontal_scroll_mode != ScrollContainer.SCROLL_MODE_DISABLED:
				beyond = beyond.merge(Rect2(ink.position.x, view.position.y, ink.size.x, view.size.y))
			if frame.vertical_scroll_mode != ScrollContainer.SCROLL_MODE_DISABLED:
				beyond = beyond.merge(Rect2(view.position.x, ink.position.y, view.size.x, ink.size.y))
		if not beyond.encloses(ink):
			return true
		var start := ink.position.clamp(view.position, view.end)
		ink = Rect2(start, ink.end.clamp(view.position, view.end) - start)
	return not Rect2(Vector2.ZERO, root.size).grow(1).encloses(ink)


func part_in_view(shown: Control, ink: Rect2) -> Rect2:
	for frame in frames_around(shown):
		ink = ink.intersection(frame.get_global_rect())
	return ink


func frames_around(shown: Control) -> Array[Control]:
	var frames: Array[Control] = []
	var around := shown.get_parent_control()
	while around:
		if around is ScrollContainer or around.clip_contents:
			frames.append(around)
		around = around.get_parent_control()
	return frames
