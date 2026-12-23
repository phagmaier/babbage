class_name NumberField
extends LineEdit

signal typed(new_text: String)

var shown_text := ""


func _init() -> void:
	theme_type_variation = GameTheme.DIAL_FIELD
	context_menu_enabled = false
	select_all_on_focus = true
	keep_editing_on_text_submit = true
	focus_entered.connect(start_typing)
	focus_exited.connect(submit)
	text_submitted.connect(func(_text: String) -> void: submit())
	gui_input.connect(cancel_typing)


func start_typing() -> void:
	if not is_editing():
		edit()


func submit() -> void:
	var new_text := text
	if new_text == shown_text:
		return
	text = shown_text
	typed.emit(new_text)
	select_all()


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
