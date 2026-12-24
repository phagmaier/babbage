class_name ReadableScroll
extends ScrollContainer


func _notification(what: int) -> void:
	if what == NOTIFICATION_ACCESSIBILITY_UPDATE:
		ScreenReader.list_all_inside(self)
