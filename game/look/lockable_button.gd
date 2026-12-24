class_name LockableButton
extends Button


func responses() -> Dictionary[AccessibilityServer.AccessibilityAction, Callable]:
	return {AccessibilityServer.ACTION_CLICK: be_pressed}


func be_pressed(_request: Variant) -> void:
	if toggle_mode:
		button_pressed = not button_pressed
	pressed.emit()


func _notification(what: int) -> void:
	if what == NOTIFICATION_ACCESSIBILITY_UPDATE:
		ScreenReader.offer_responses(self)
