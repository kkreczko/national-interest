class_name InsiderPicker
extends VBoxContainer

var form: ActionForm
var param := ""
var chosen: Array = []
var _rows := VBoxContainer.new()

static func create(f: ActionForm, id: String) -> InsiderPicker:
	var p := InsiderPicker.new()
	p.form = f
	p.param = id
	return p

func _ready() -> void:
	add_child(Kit.dim(Kit.t("ui.insiders.about")))
	add_child(_rows)
	var pick := EntityPicker.create(["person"], Game.me())
	pick.picked.connect(_add)
	add_child(pick)

func _add(e: Dictionary) -> void:
	if e.is_empty() or chosen.has(e.id):
		return
	chosen.append(e.id)
	form.set_param(param, chosen.duplicate())
	var r: Dictionary = await Net.ask("people.insider", {"person": e.id, "country": Game.me()})
	if not is_inside_tree():
		return
	var line := Kit.row()
	if r.ok:
		var p: Dictionary = r.result
		line.add_child(Portrait.of(p, 34))
		var about := Kit.col(0)
		about.add_child(Kit.text(p.name))
		about.add_child(Kit.text("%s · %s %s · %s %s" % [p.position, Kit.t("trait.loyalty"), I18n.percent(p.loyalty, 0), Kit.t("ui.opinion"), Kit.signed(p.opinion)], 13, Look.CHALK_DIM))
		if p.risky:
			about.add_child(Kit.text(Kit.t("ui.risky"), 13, Look.CINNABAR.lightened(0.2)))
		line.add_child(about)
	else:
		line.add_child(Kit.wide(Kit.text(e.name)))
	line.add_child(Kit.button("×", func() -> void:
		chosen.erase(e.id)
		form.set_param(param, chosen.duplicate())
		line.queue_free()))
	_rows.add_child(line)
