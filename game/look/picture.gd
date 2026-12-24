class_name Picture
extends Control


func _notification(what: int) -> void:
	if what == NOTIFICATION_ACCESSIBILITY_UPDATE:
		ScreenReader.list_as(self, AccessibilityServer.ROLE_IMAGE)
