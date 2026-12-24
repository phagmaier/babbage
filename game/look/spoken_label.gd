class_name SpokenLabel
extends Label


func _notification(what: int) -> void:
	ScreenReader.report_part_in_view(self, what)
	if what == NOTIFICATION_ACCESSIBILITY_UPDATE and accessibility_name:
		AccessibilityServer.update_set_value(get_accessibility_element(), accessibility_name)
