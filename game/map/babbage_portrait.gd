class_name BabbagePortrait
extends Control

const SHRINK := 0.35
const OUTLINE := 6

var figure: BabbageFigure


func _init() -> void:
	custom_minimum_size = BabbageFigure.EXTENT * SHRINK


func show_progress(campaign: Campaign) -> void:
	if figure:
		figure.queue_free()
	figure = BabbageFigure.new()
	figure.scale = Vector2(SHRINK, SHRINK)
	figure.outline = OUTLINE
	add_child(figure)
	for index in range(campaign.level_count() - 1, -1, -1):
		var level := campaign.level(index)
		if level and campaign.is_solved(index) and not level.ending().is_empty():
			figure.stand_awake(campaign.solved_dials(index), level.speaks())
			return
	figure.sleep()
