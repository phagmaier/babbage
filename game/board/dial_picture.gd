class_name DialPicture
extends TextureRect

var shades := PackedByteArray()


func _init() -> void:
	texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	self_modulate = Palette.TEXT


func show_shades(new_shades: PackedByteArray, across: int) -> void:
	if new_shades == shades:
		return
	shades = new_shades
	@warning_ignore("integer_division")
	var down := shades.size() / across
	var image := Image.create_from_data(across, down, false, Image.FORMAT_L8, shades)
	if texture:
		(texture as ImageTexture).update(image)
	else:
		texture = ImageTexture.create_from_image(image)
