class_name ScreenReader


static func list_all_inside(view: Control) -> void:
	AccessibilityServer.update_set_flag(
		view.get_accessibility_element(), AccessibilityServer.FLAG_CLIPS_CHILDREN, false
	)


static func list_as(control: Control, role: AccessibilityServer.AccessibilityRole) -> void:
	AccessibilityServer.update_set_role(control.get_accessibility_element(), role)


static func offer(
	control: Control, action: AccessibilityServer.AccessibilityAction, response: Callable
) -> void:
	AccessibilityServer.update_add_action(
		control.get_accessibility_element(),
		action,
		func(request: Variant) -> void:
			if control.get_focus_mode_with_override() != Control.FOCUS_NONE:
				response.call(request)
	)
