class_name InputLock


static func set_locked(control: Control, is_locked: bool) -> void:
	control.mouse_behavior_recursive = (
		Control.MOUSE_BEHAVIOR_DISABLED if is_locked else Control.MOUSE_BEHAVIOR_INHERITED
	)
	control.focus_behavior_recursive = (
		Control.FOCUS_BEHAVIOR_DISABLED if is_locked else Control.FOCUS_BEHAVIOR_INHERITED
	)
