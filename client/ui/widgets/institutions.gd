class_name Institutions
extends VBoxContainer

var _lists := {}

func _editor(i: Dictionary, box: VBoxContainer) -> void:
	var pick := {}
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 14)
	for k in ["provider", "funding", "access"]:
		var o := OptionButton.new()
		o.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for j in _lists[k].size():
			o.add_item(_lists[k][j].name)
			if _lists[k][j].id == i.now[k]:
				o.select(j)
		pick[k] = o
		grid.add_child(Kit.text(Kit.t("inst." + k), 14))
		grid.add_child(o)
	var months := NumberField.new()
	months.max_value = 240
	months.step = 6
	grid.add_child(Kit.text(Kit.t("inst.months"), 14))
	grid.add_child(months)
	var pay := NumberField.new()
	pay.max_value = 100
	pay.step = 5
	pay.value = 100
	grid.add_child(Kit.text(Kit.t("inst.compensation"), 14))
	grid.add_child(pay)
	box.add_child(grid)
	var out := Kit.col(8)
	box.add_child(Kit.row([Kit.button(Kit.t("programme.forecast"), func() -> void:
		var op := {"op": "institution", "institution": i.id, "months": int(months.value), "compensation": pay.value / 100.0}
		var changed := false
		for k in pick:
			var id: String = _lists[k][pick[k].selected].id
			if id != i.now[k]:
				op[k] = id
				changed = true
		Kit.clear(out)
		if not changed:
			out.add_child(Kit.dim(Kit.t("inst.same"), 14))
			return
		out.add_child(LawVote.create({"title": Kit.t("inst.title", {"name": i.name}), "text": "", "ops": [op], "changes": []})), true)]))
	box.add_child(out)
