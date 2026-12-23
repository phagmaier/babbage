class_name GameTheme

const NODE_TITLE := &"NodeTitle"
const NODE_VALUE := &"NodeValue"
const MUTED_LABEL := &"MutedLabel"
const PART_PANEL := &"PartPanel"
const END_PANEL := &"EndPanel"


static func build() -> Theme:
	var theme := Theme.new()
	theme.default_font_size = 16
	theme.set_color(&"font_color", &"Label", Palette.TEXT)
	add_label(theme, MUTED_LABEL, 14, Palette.MUTED)
	add_label(theme, NODE_TITLE, 14, Palette.MUTED)
	add_label(theme, NODE_VALUE, 20, Palette.MUTED)
	theme.set_font(&"font", NODE_VALUE, value_font())
	add_panel(theme, PART_PANEL, Palette.PART_EDGE)
	add_panel(theme, END_PANEL, Palette.LINE)
	add_buttons(theme)
	return theme


static func add_label(theme: Theme, variation: StringName, font_size: int, color: Color) -> void:
	theme.set_type_variation(variation, &"Label")
	theme.set_font_size(&"font_size", variation, font_size)
	theme.set_color(&"font_color", variation, color)


static func add_panel(theme: Theme, variation: StringName, edge: Color) -> void:
	theme.set_type_variation(variation, &"Panel")
	theme.set_stylebox(&"panel", variation, box(Palette.PANEL, edge, 1))


static func add_buttons(theme: Theme) -> void:
	for state: StringName in [&"font_color", &"font_hover_color", &"font_pressed_color", &"font_focus_color"]:
		theme.set_color(state, &"Button", Palette.TEXT)
	theme.set_stylebox(&"normal", &"Button", button_box(Palette.INK, Palette.LINE, 1))
	theme.set_stylebox(&"hover", &"Button", button_box(Palette.INK, Palette.MUTED, 1))
	theme.set_stylebox(&"pressed", &"Button", button_box(Palette.LINE, Palette.MUTED, 1))
	var focus := button_box(Color.TRANSPARENT, Palette.TEXT, 3)
	focus.set_expand_margin_all(4)
	theme.set_stylebox(&"focus", &"Button", focus)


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


static func value_font() -> SystemFont:
	var font := SystemFont.new()
	font.font_names = PackedStringArray(["JetBrains Mono", "Consolas", "Menlo", "monospace"])
	font.font_weight = 600
	return font
