class_name Palette

const INK := Color("0f1a22")
const PANEL := Color("16242e")
const BOARD := Color("12202a")
const LINE := Color("2c4250")
const PART_EDGE := Color("4a6473")
const TEXT := Color("f3ecdd")
const MUTED := Color("a9b8bd")
const FORWARD := Color("7fd6ca")
const BLAME := Color("ffa25c")
const HELD_OUT := Color("b39dff")
const PASS := Color("a4dc7c")
const FAIL := Color("ff8a80")


static func signal_color(is_blame: bool) -> Color:
	return BLAME if is_blame else FORWARD
