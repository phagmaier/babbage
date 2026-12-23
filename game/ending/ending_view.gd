class_name EndingView
extends HBoxContainer

signal left
signal level_requested(index: int)

@onready var figure: BabbageFigure = %Figure
@onready var heading: Label = %Heading
@onready var paragraphs: VBoxContainer = %Paragraphs
@onready var best_error: Label = %BestError
@onready var next_button: Button = %NextButton
@onready var map_button: Button = %MapButton


func open(campaign: Campaign, index: int, hide_focus: bool) -> void:
	heading.text = "End of chapter %d" % campaign.chapter(index)
	for paragraph in campaign.level(index).ending():
		var label := Label.new()
		label.text = paragraph
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		paragraphs.add_child(label)
	best_error.visible = campaign.level(index).is_tuned()
	best_error.text = "Your best average error: %s" % campaign.best_error_text(index)
	var next := campaign.next_open_level(index)
	next_button.visible = next != Campaign.NO_LEVEL
	next_button.pressed.connect(func() -> void: level_requested.emit(next))
	map_button.pressed.connect(left.emit)
	(next_button if next_button.visible else map_button).grab_focus(hide_focus)
	figure.wake(campaign.solved_dials(index))
