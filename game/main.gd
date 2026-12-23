extends CenterContainer

const INPUT := 3.0
const DIAL := 4.0


func _ready() -> void:
	$Guess.text = "%s × %s = %s" % [
		format_number(INPUT), format_number(DIAL), format_number(Machine.guess(INPUT, DIAL))
	]


func format_number(value: float) -> String:
	return String.num(value).trim_suffix(".0")
