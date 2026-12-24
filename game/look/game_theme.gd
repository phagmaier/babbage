class_name GameTheme

const NODE_TITLE := &"NodeTitle"
const NODE_VALUE := &"NodeValue"
const NODE_LIST := &"NodeList"
const MUTED_LABEL := &"MutedLabel"
const DIAL_FIELD := &"DialField"
const PART_PANEL := &"PartPanel"
const END_PANEL := &"EndPanel"
const NODE_TITLE_SIZE := 14
const TITLE := &"TitleLabel"
const GOAL := &"GoalLabel"
const HEADING := &"HeadingLabel"
const SPOKEN := &"SpokenLabel"
const PRIMARY_BUTTON := &"PrimaryButton"
const SMALL_BUTTON := &"SmallButton"
const PART_DRAWER := &"PartDrawer"
const BOARD_SCROLL := &"BoardScroll"
const CASE_CARD := &"CaseCard"
const PASSED_CASE := &"PassedCase"
const MISSED_CASE := &"MissedCase"
const NEXT_CARD := &"NextCard"
const PART_NAME := &"PartName"


static func build() -> Theme:
	var theme := Theme.new()
	theme.default_font_size = 16
	theme.set_color(&"font_color", &"Label", Palette.TEXT)
	add_label(theme, MUTED_LABEL, 14, Palette.MUTED)
	add_label(theme, NODE_TITLE, NODE_TITLE_SIZE, Palette.MUTED)
	add_label(theme, NODE_VALUE, 20, Palette.MUTED)
	theme.set_font(&"font", NODE_VALUE, value_font())
	add_label(theme, NODE_LIST, 14, Palette.MUTED)
	theme.set_font(&"font", NODE_LIST, bold_font())
	theme.set_constant(&"line_spacing", NODE_LIST, -5)
	add_label(theme, TITLE, 28, Palette.TEXT)
	add_label(theme, HEADING, 20, Palette.TEXT)
	add_label(theme, SPOKEN, 24, Palette.FORWARD)
	add_label(theme, GOAL, 16, Palette.TEXT)
	theme.set_font(&"font", GOAL, bold_font())
	add_panel(theme, PART_PANEL, Palette.PART_EDGE)
	add_panel(theme, END_PANEL, Palette.LINE)
	add_part_drawer(theme)
	add_board_scroll(theme)
	add_dial_field(theme)
	add_buttons(theme)
	add_primary_button(theme, PRIMARY_BUTTON)
	add_primary_button(theme, NEXT_CARD)
	theme.set_font_size(&"font_size", NEXT_CARD, 14)
	add_part_name(theme)
	add_small_button(theme)
	add_case_card(theme, CASE_CARD, Palette.TEXT, Palette.LINE)
	add_case_card(theme, PASSED_CASE, Palette.PASS, Palette.PASS)
	add_case_card(theme, MISSED_CASE, Palette.FAIL, Palette.FAIL)
	add_item_list(theme)
	add_code_edit(theme)
	add_slider(theme)
	theme.set_stylebox(&"focus", &"ScrollContainer", without_margins(focus_box()))
	return theme


static func add_label(theme: Theme, variation: StringName, font_size: int, color: Color) -> void:
	theme.set_type_variation(variation, &"Label")
	theme.set_font_size(&"font_size", variation, font_size)
	theme.set_color(&"font_color", variation, color)


static func add_panel(theme: Theme, variation: StringName, edge: Color) -> void:
	theme.set_type_variation(variation, &"Panel")
	theme.set_stylebox(&"panel", variation, box(Palette.PANEL, edge, 1))


static func add_part_drawer(theme: Theme) -> void:
	theme.set_type_variation(PART_DRAWER, &"ScrollContainer")
	var panel := box(Palette.PANEL, Palette.PART_EDGE, 1)
	panel.set_content_margin_all(12)
	theme.set_stylebox(&"panel", PART_DRAWER, panel)


static func add_board_scroll(theme: Theme) -> void:
	theme.set_type_variation(BOARD_SCROLL, &"ScrollContainer")
	theme.set_stylebox(&"panel", BOARD_SCROLL, without_margins(box(Palette.BOARD, Palette.LINE, 1)))
	theme.set_stylebox(
		&"focus", BOARD_SCROLL, without_margins(box(Color.TRANSPARENT, Palette.TEXT, 2))
	)


static func add_dial_field(theme: Theme) -> void:
	theme.set_type_variation(DIAL_FIELD, &"LineEdit")
	theme.set_font(&"font", DIAL_FIELD, value_font())
	theme.set_font_size(&"font_size", DIAL_FIELD, 18)
	theme.set_color(&"font_color", DIAL_FIELD, Palette.FORWARD)
	theme.set_color(&"font_selected_color", DIAL_FIELD, Palette.TEXT)
	theme.set_color(&"selection_color", DIAL_FIELD, Palette.PART_EDGE)
	theme.set_color(&"caret_color", DIAL_FIELD, Palette.TEXT)
	theme.set_constant(&"minimum_character_width", DIAL_FIELD, 0)
	var normal := box(Palette.INK, Palette.LINE, 1)
	normal.set_content_margin_all(5)
	theme.set_stylebox(&"normal", DIAL_FIELD, normal)
	theme.set_stylebox(&"focus", DIAL_FIELD, box(Color.TRANSPARENT, Palette.TEXT, 2))


static func add_buttons(theme: Theme) -> void:
	set_button_text(theme, &"Button", Palette.TEXT)
	theme.set_color(&"font_disabled_color", &"Button", Palette.MUTED)
	theme.set_stylebox(&"normal", &"Button", button_box(Palette.INK, Palette.LINE, 1))
	theme.set_stylebox(&"hover", &"Button", button_box(Palette.INK, Palette.MUTED, 1))
	theme.set_stylebox(&"pressed", &"Button", button_box(Palette.LINE, Palette.MUTED, 1))
	theme.set_stylebox(&"hover_pressed", &"Button", button_box(Palette.LINE, Palette.TEXT, 1))
	theme.set_stylebox(&"disabled", &"Button", button_box(Palette.INK, Palette.LINE, 1))
	theme.set_stylebox(&"focus", &"Button", focus_box())


static func add_primary_button(theme: Theme, variation: StringName) -> void:
	theme.set_type_variation(variation, &"Button")
	set_button_text(theme, variation, Palette.INK)
	theme.set_font(&"font", variation, bold_font())
	theme.set_stylebox(&"normal", variation, button_box(Palette.TEXT, Palette.TEXT, 1))
	theme.set_stylebox(&"hover", variation, button_box(Color.WHITE, Color.WHITE, 1))
	theme.set_stylebox(&"pressed", variation, button_box(Palette.MUTED, Palette.MUTED, 1))


static func add_part_name(theme: Theme) -> void:
	add_label(theme, PART_NAME, 14, Palette.TEXT)
	var plate := box(Palette.PANEL, Palette.PANEL, 0)
	plate.content_margin_left = 10
	plate.content_margin_right = 10
	plate.content_margin_top = 4
	plate.content_margin_bottom = 4
	theme.set_stylebox(&"normal", PART_NAME, plate)


static func add_small_button(theme: Theme) -> void:
	theme.set_type_variation(SMALL_BUTTON, &"Button")
	theme.set_font_size(&"font_size", SMALL_BUTTON, 14)
	for state: StringName in [&"normal", &"hover", &"pressed", &"hover_pressed"]:
		var style: StyleBoxFlat = theme.get_stylebox(state, &"Button").duplicate()
		style.set_content_margin_all(2)
		theme.set_stylebox(state, SMALL_BUTTON, style)
	theme.set_stylebox(&"focus", SMALL_BUTTON, box(Color.TRANSPARENT, Palette.TEXT, 2))


static func add_case_card(theme: Theme, variation: StringName, text: Color, edge: Color) -> void:
	theme.set_type_variation(variation, &"Button")
	theme.set_font_size(&"font_size", variation, 14)
	set_button_text(theme, variation, text)
	theme.set_stylebox(&"normal", variation, button_box(Palette.INK, edge, 1))
	theme.set_stylebox(&"hover", variation, button_box(Palette.PANEL, edge, 1))
	theme.set_stylebox(&"pressed", variation, button_box(Palette.LINE, edge, 2))
	theme.set_stylebox(&"hover_pressed", variation, button_box(Palette.LINE, edge, 2))


static func add_item_list(theme: Theme) -> void:
	var panel := box(Palette.INK, Palette.LINE, 1)
	panel.set_content_margin_all(5)
	theme.set_stylebox(&"panel", &"ItemList", panel)
	theme.set_stylebox(&"focus", &"ItemList", box(Color.TRANSPARENT, Palette.TEXT, 2))
	theme.set_font_size(&"font_size", &"ItemList", 14)
	theme.set_constant(&"h_separation", &"ItemList", 6)
	theme.set_constant(&"v_separation", &"ItemList", 2)
	for state: StringName in [
		&"font_color", &"font_hovered_color", &"font_selected_color", &"font_hovered_selected_color"
	]:
		theme.set_color(state, &"ItemList", Palette.TEXT)
	for state: StringName in [&"hovered", &"cursor_unfocused", &"selected"]:
		theme.set_stylebox(state, &"ItemList", StyleBoxEmpty.new())
	for state: StringName in [&"cursor", &"selected_focus", &"hovered_selected_focus"]:
		theme.set_stylebox(state, &"ItemList", box(Color.TRANSPARENT, Palette.TEXT, 1))
	theme.set_stylebox(&"hovered_selected", &"ItemList", StyleBoxEmpty.new())


static func add_code_edit(theme: Theme) -> void:
	theme.set_font(&"font", &"CodeEdit", code_font())
	theme.set_font_size(&"font_size", &"CodeEdit", 16)
	theme.set_color(&"font_color", &"CodeEdit", Palette.TEXT)
	theme.set_color(&"font_selected_color", &"CodeEdit", Palette.TEXT)
	theme.set_color(&"font_readonly_color", &"CodeEdit", Palette.MUTED)
	theme.set_color(&"selection_color", &"CodeEdit", Palette.PART_EDGE)
	theme.set_color(&"caret_color", &"CodeEdit", Palette.TEXT)
	theme.set_color(&"current_line_color", &"CodeEdit", Palette.PANEL)
	theme.set_color(&"line_number_color", &"CodeEdit", Palette.MUTED)
	var page := box(Palette.INK, Palette.LINE, 1)
	page.set_content_margin_all(8)
	theme.set_stylebox(&"normal", &"CodeEdit", page)
	theme.set_stylebox(&"read_only", &"CodeEdit", page)
	theme.set_stylebox(&"focus", &"CodeEdit", box(Color.TRANSPARENT, Palette.TEXT, 2))


static func add_slider(theme: Theme) -> void:
	var track := box(Palette.LINE, Palette.LINE, 1)
	track.content_margin_top = 3
	track.content_margin_bottom = 3
	theme.set_stylebox(&"slider", &"HSlider", track)
	for state: StringName in [&"grabber_area", &"grabber_area_highlight"]:
		theme.set_stylebox(state, &"HSlider", box(Palette.FORWARD, Palette.FORWARD, 1))


static func set_button_text(theme: Theme, type: StringName, color: Color) -> void:
	for state: StringName in [
		&"font_color",
		&"font_hover_color",
		&"font_pressed_color",
		&"font_hover_pressed_color",
		&"font_focus_color",
	]:
		theme.set_color(state, type, color)


static func focus_box() -> StyleBoxFlat:
	var focus := button_box(Color.TRANSPARENT, Palette.TEXT, 3)
	focus.set_expand_margin_all(4)
	return focus


static func without_margins(style: StyleBoxFlat) -> StyleBoxFlat:
	style.set_content_margin_all(0)
	return style


static func button_box(fill: Color, edge: Color, edge_width: int) -> StyleBoxFlat:
	var style := box(fill, edge, edge_width)
	style.content_margin_left = 14
	style.content_margin_right = 14
	style.content_margin_top = 7
	style.content_margin_bottom = 7
	return style


static func box(fill: Color, edge: Color, edge_width: int) -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = fill
	style.border_color = edge
	style.set_border_width_all(edge_width)
	style.set_corner_radius_all(8)
	return style


static func code_font() -> SystemFont:
	var font := SystemFont.new()
	font.font_names = PackedStringArray(["JetBrains Mono", "Consolas", "Menlo", "monospace"])
	return font


static func value_font() -> SystemFont:
	var font := code_font()
	font.font_weight = 600
	return font


static func bold_font() -> FontVariation:
	var font := FontVariation.new()
	font.base_font = ThemeDB.fallback_font
	font.variation_embolden = 0.6
	return font
