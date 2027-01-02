class_name LawVote
extends VBoxContainer

var draft := {}
var host: PanelBase

static func create(d: Dictionary) -> LawVote:
	var v := LawVote.new()
	v.draft = d
	return v

func _ready() -> void:
	add_theme_constant_override("separation", 8)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var r: Dictionary = await Net.ask("politics.forecast", {"ops": draft.ops, "country": Game.me()})
	if not is_inside_tree():
		return
	if not r.ok:
		add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	var f: Dictionary = r.result
	DraftPage.sheet(self, f)

static func exposure_view(list: Array) -> Control:
	var c := Kit.col(4)
	if list.is_empty():
		return c
	c.add_child(Kit.text(Kit.t("ui.exposure"), 15, Look.TEXT_DIM))
	for x in list.slice(0, 12):
		c.add_child(Kit.row([Kit.wide(Kit.entity(x.ref, x.name, 15)), Kit.wide(Kit.text(x.text, 13, Look.TEXT_DIM)), Kit.signed_bar(x.magnitude, 80)]))
	return c
