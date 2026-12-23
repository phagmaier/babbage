class_name DialView
extends PartView

const DIAL_TITLE_LEFT := 14.0
const DIAL_PLACE := Vector2(10, 37)


static func create_dial(id: int, part_title: String) -> DialView:
	var view := DialView.new()
	view.build(id, part_title, 0)
	view.title_label.position.x = DIAL_TITLE_LEFT
	view.value_labels[0].hide()
	view.add_dial(DIAL_PLACE)
	return view
