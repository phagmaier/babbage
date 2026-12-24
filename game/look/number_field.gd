class_name NumberField
extends LineEdit

signal typed(new_text: String)

var shown_text := ""
var takes_repeats := false


func _init() -> void:
	theme_type_variation = GameTheme.DIAL_FIELD
	context_menu_enabled = false
	select_all_on_focus = true
	keep_editing_on_text_submit = true
	focus_entered.connect(start_typing)
	focus_exited.connect(submit)
	text_submitted.connect(func(_text: String) -> void: submit(takes_repeats))
	gui_input.connect(cancel_typing)


func start_typing() -> void:
	if not is_editing():
		edit()


func submit(even_if_unchanged := false) -> void:
	var new_text := text
	if new_text == shown_text and not even_if_unchanged:
		return
	text = shown_text
	typed.emit(new_text)
	select_all()


func responses() -> Dictionary[AccessibilityServer.AccessibilityAction, Callable]:
	return {
		AccessibilityServer.ACTION_SET_VALUE: replace_text,
		AccessibilityServer.ACTION_REPLACE_SELECTED_TEXT: insert_text_at_caret,
		AccessibilityServer.ACTION_SHOW_CONTEXT_MENU: keep_menu_closed,
	}


func replace_text(new_text: String) -> void:
	text = new_text
	submit(takes_repeats)


func keep_menu_closed(_request: Variant) -> void:
	pass


func cancel_typing(event: InputEvent) -> void:
	if event.is_action_pressed(&"ui_cancel") and text != shown_text:
		accept_event()
		text = shown_text
		select_all()


func show_text(new_text: String) -> void:
	var is_untouched := text == shown_text
	shown_text = new_text
	if is_untouched:
		text = new_text


func _notification(what: int) -> void:
	ScreenReader.report_part_in_view(self, what)
	if what == NOTIFICATION_ACCESSIBILITY_UPDATE:
		ScreenReader.offer_responses(self)
