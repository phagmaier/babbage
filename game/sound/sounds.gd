class_name Sounds
extends Node

enum Effect { CONNECTED, REFUSED, PASSED, FAILED }

const MASTER_BUS := 0
const LOUDNESS_CURVE := 2.0
const FIRST_LETTER := 97
const LETTER_COUNT := 26
const LETTER_PITCHES: Array[float] = [147, 165, 185, 220, 247, 294, 330]
const PITCH_STRIDE := 3
const VOWELS: Dictionary[String, Array] = {
	"a": [800.0, 1200.0],
	"e": [500.0, 1900.0],
	"i": [300.0, 2300.0],
	"o": [450.0, 850.0],
	"u": [320.0, 700.0],
	"y": [300.0, 2000.0],
}
const CLOSED_MOUTH: Array[float] = [250.0, 1000.0]

static var effects: Dictionary[Effect, AudioStreamWAV] = {}
static var letters: Array[AudioStreamWAV] = []

var settings: SoundSettings
var players: Dictionary[Effect, AudioStreamPlayer] = {}
var voice := AudioStreamPlayer.new()


func _ready() -> void:
	if effects.is_empty():
		make_effects()
		make_letters()
	for effect in effects:
		players[effect] = AudioStreamPlayer.new()
		players[effect].stream = effects[effect]
		add_child(players[effect])
	add_child(voice)


func _notification(what: int) -> void:
	if what == NOTIFICATION_ACCESSIBILITY_UPDATE:
		AccessibilityServer.update_set_flag(
			get_accessibility_element(), AccessibilityServer.FLAG_HIDDEN, true
		)


static func make_effects() -> void:
	effects = {
		Effect.CONNECTED: Tone.struck({0.0: 587.0}, 0.16, 0.4),
		Effect.REFUSED: Tone.struck({0.0: 247.0, 0.09: 233.0}, 0.12, 0.6),
		Effect.PASSED: Tone.struck({0.0: 440.0, 0.1: 554.0, 0.2: 659.0, 0.3: 880.0}, 0.6, 0.45),
		Effect.FAILED: Tone.struck({0.0: 330.0, 0.17: 262.0}, 0.4, 0.45),
	}


static func make_letters() -> void:
	for place in LETTER_COUNT:
		var pitch := LETTER_PITCHES[place * PITCH_STRIDE % LETTER_PITCHES.size()]
		var letter := String.chr(FIRST_LETTER + place)
		if VOWELS.has(letter):
			letters.append(Tone.spoken(pitch, Array(VOWELS[letter], TYPE_FLOAT, &"", null), 0.1, 0.4))
		else:
			letters.append(Tone.spoken(pitch, CLOSED_MOUTH, 0.06, 0.35))


func open(settings_path: String) -> void:
	settings = SoundSettings.load_from(settings_path)
	apply_settings()


func turn_volume(volume: float) -> void:
	settings.volume = volume
	settings.is_muted = false
	apply_settings()


func mute(is_muted: bool) -> void:
	settings.is_muted = is_muted
	apply_settings()


func apply_settings() -> void:
	AudioServer.set_bus_volume_linear(MASTER_BUS, pow(settings.volume, LOUDNESS_CURVE))
	AudioServer.set_bus_mute(MASTER_BUS, settings.is_muted)


func play(effect: Effect) -> void:
	players[effect].play()


func say_letter(letter: int) -> void:
	var place := letter - FIRST_LETTER
	if place >= 0 and place < LETTER_COUNT:
		voice.stream = letters[place]
		voice.play()
