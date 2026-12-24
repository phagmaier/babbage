class_name EndingView
extends HBoxContainer

signal left
signal level_requested(index: int)
signal letter_said(letter: int)

const SECONDS_PER_LETTER := 0.07
const ALL_NEW := "All of them are new. None is among the 6,857 names Babbage trained on."
const NONE_NEW := "All of them are among the 6,857 names Babbage trained on."
const SOME_NEW := "Babbage trained on %s. The others are new: they aren’t among its 6,857 names."

var campaign: Campaign
var level_index: int
var voice: Voice
var speech: Speech
var speaking: Tween

@onready var figure: BabbageFigure = %Figure
@onready var heading: Label = %Heading
@onready var paragraphs: VBoxContainer = %Paragraphs
@onready var best_error: Label = %BestError
@onready var speech_area: VBoxContainer = %Speech
@onready var words: Label = %Words
@onready var origin: Label = %Origin
@onready var speak_button: Button = %SpeakButton
@onready var next_button: Button = %NextButton
@onready var map_button: Button = %MapButton


func _ready() -> void:
	set_process(false)
	speak_button.pressed.connect(speak)


func open(for_campaign: Campaign, index: int, hide_focus: bool) -> void:
	campaign = for_campaign
	level_index = index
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
	if campaign.level(index).speaks():
		begin_speaking()


func begin_speaking() -> void:
	voice = campaign.voice()
	speech_area.show()
	speak_button.visible = voice.refusal.is_empty()
	if voice.refusal:
		words.hide()
		origin.text = voice.refusal
	else:
		figure.has_voice = true
		speak()


func speak() -> void:
	speech = voice.finale(campaign.temperature(level_index), randi())
	set_process(true)


func _process(_delta: float) -> void:
	speech.advance()
	if speech.is_over():
		set_process(false)
		say_names()


func say_names() -> void:
	var names := speech.names()
	words.text = ", ".join(names)
	origin.text = speech.trouble() if speech.trouble() else origin_text(names)
	words.visible_characters = 0
	origin.modulate.a = 0.0
	if speaking:
		speaking.kill()
	speaking = create_tween()
	speaking.tween_method(say_letters, 0, words.text.length(), words.text.length() * SECONDS_PER_LETTER)
	speaking.tween_callback(figure.fall_silent)
	speaking.tween_property(origin, ^"modulate:a", 1.0, 0.4)


func say_letters(count: int) -> void:
	if count == words.visible_characters:
		return
	words.visible_characters = count
	var letter := words.text.unicode_at(maxi(count - 1, 0))
	figure.say(letter)
	letter_said.emit(letter)


func origin_text(names: PackedStringArray) -> String:
	var known := PackedStringArray()
	for place in names.size():
		if not speech.is_new(place):
			known.append("“%s”" % names[place])
	if known.is_empty():
		return ALL_NEW
	if known.size() == names.size():
		return NONE_NEW
	if known.size() == 1:
		return SOME_NEW % known[0]
	return SOME_NEW % (", ".join(known.slice(0, -1)) + " and " + known[-1])
