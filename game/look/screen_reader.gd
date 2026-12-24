class_name ScreenReader

const SMALLEST_PART := Vector2.ONE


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


static func report_part_in_view(control: Control, what: int) -> void:
	match what:
		Node.NOTIFICATION_ENTER_TREE:
			control.set_notify_transform(true)
		CanvasItem.NOTIFICATION_TRANSFORM_CHANGED:
			control.queue_accessibility_update()
		Node.NOTIFICATION_ACCESSIBILITY_UPDATE:
			AccessibilityServer.update_set_bounds(
				control.get_accessibility_element(), part_in_view(control)
			)


static func part_in_view(control: Control) -> Rect2:
	var part := control.get_global_rect()
	var around := control.get_parent_control()
	while around:
		if around is ScrollContainer or around.clip_contents:
			part = nearest_part(part, around.get_global_rect())
		around = around.get_parent_control()
	return Rect2(part.position - control.global_position, part.size)


static func nearest_part(rect: Rect2, view: Rect2) -> Rect2:
	var start := rect.position.clamp(view.position, view.end - SMALLEST_PART)
	return Rect2(start, rect.end.clamp(start + SMALLEST_PART, view.end) - start)
