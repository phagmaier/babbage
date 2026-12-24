class_name LockableButton
extends Button


func responses() -> Dictionary[AccessibilityServer.AccessibilityAction, Callable]:
	return {AccessibilityServer.ACTION_CLICK: be_pressed}


func be_pressed(_request: Variant) -> void:
	if toggle_mode:
		button_pressed = not button_pressed
	pressed.emit()


func _notification(what: int) -> void:
	ScreenReader.report_part_in_view(self, what)
	if what == NOTIFICATION_ACCESSIBILITY_UPDATE:
		ScreenReader.offer_responses(self)
