class_name ConfirmButton
extends VBoxContainer

signal confirmed
signal question_shown(choices: Control)

@export var action: String
@export_multiline var warning: String

var ask_button := LockableButton.new()
var warning_label := Label.new()
var choices := HBoxContainer.new()
var confirm_button := LockableButton.new()
var cancel_button := LockableButton.new()


func _ready() -> void:
	add_theme_constant_override(&"separation", 8)
	choices.add_theme_constant_override(&"separation", 12)
	ask_button.text = action
	ask_button.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	warning_label.text = warning
	warning_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	warning_label.accessibility_live = AccessibilityServer.LIVE_POLITE
	confirm_button.text = action
	cancel_button.text = "Cancel"
	ask_button.pressed.connect(ask)
	confirm_button.pressed.connect(confirm)
	cancel_button.pressed.connect(fold)
	choices.add_child(confirm_button)
	choices.add_child(cancel_button)
	for part: Control in [ask_button, warning_label, choices]:
		add_child(part)
	show_question(false)


func ask() -> void:
	var hide_focus := not ask_button.has_focus(true)
	show_question(true)
	cancel_button.grab_focus(hide_focus)
	await get_tree().process_frame
	question_shown.emit(choices)


func confirm() -> void:
	fold()
	confirmed.emit()


func fold() -> void:
	var hide_focus := not (cancel_button.has_focus(true) or confirm_button.has_focus(true))
	show_question(false)
	ask_button.grab_focus(hide_focus)


func set_locked(is_locked: bool) -> void:
	show_question(false)
	ask_button.disabled = is_locked
	ask_button.focus_mode = Control.FOCUS_NONE if is_locked else Control.FOCUS_ALL


func show_question(is_asking: bool) -> void:
	ask_button.visible = not is_asking
	warning_label.visible = is_asking
	choices.visible = is_asking


func _unhandled_key_input(event: InputEvent) -> void:
	if choices.is_visible_in_tree() and event.is_action_pressed(&"ui_cancel"):
		get_viewport().set_input_as_handled()
		fold()
