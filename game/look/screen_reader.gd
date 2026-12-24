class_name ScreenReader


static func list_all_inside(view: Control) -> void:
	AccessibilityServer.update_set_flag(
		view.get_accessibility_element(), AccessibilityServer.FLAG_CLIPS_CHILDREN, false
	)


static func list_as(control: Control, role: AccessibilityServer.AccessibilityRole) -> void:
	AccessibilityServer.update_set_role(control.get_accessibility_element(), role)


static func offer_responses(control: Control) -> void:
	for action: AccessibilityServer.AccessibilityAction in control.responses():
		AccessibilityServer.update_add_action(
			control.get_accessibility_element(),
			action,
			func(request: Variant) -> void: use(control, action, request)
		)


static func use(
	control: Control, action: AccessibilityServer.AccessibilityAction, request: Variant = null
) -> void:
	if can_be_used(control):
		control.responses()[action].call(request)


static func can_be_used(control: Control) -> bool:
	if not control.is_visible_in_tree():
		return false
	if control is BaseButton and control.disabled:
		return false
	if control is TextEdit and not control.editable:
		return false
	return control.get_focus_mode_with_override() != Control.FOCUS_NONE
