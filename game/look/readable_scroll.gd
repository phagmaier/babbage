class_name ReadableScroll
extends ScrollContainer


func _notification(what: int) -> void:
	match what:
		NOTIFICATION_RESIZED:
			propagate_call(&"queue_accessibility_update")
		NOTIFICATION_ACCESSIBILITY_UPDATE:
			ScreenReader.list_all_inside(self)
