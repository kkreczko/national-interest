class_name Institutions
extends VBoxContainer

var _lists := {}

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	var r: Dictionary = await Net.ask("politics.institutions", {"country": Game.me()})
	var b: Dictionary = await Net.ask("politics.bricks", {"country": Game.me()})
	if not is_inside_tree():
		return
	if not r.ok or not b.ok:
		add_child(Kit.para(r.get("error", b.get("error", "")), 15, Look.AMBER))
		return
	_lists = {"provider": b.result.providers, "funding": b.result.fundings, "access": b.result.accesses}
	var x: Dictionary = r.result
	add_child(Kit.para(Kit.t("inst.about"), 15, Look.TEXT_DIM))
	for i in x.institutions:
		add_child(Kit.card(_one(i)))
	if not x.rules.is_empty():
		add_child(Kit.heading(Kit.t("inst.rules")))
		for q in x.rules:
			add_child(Kit.para("• " + str(q.text), 15))
	if not x.black_market.is_empty():
		add_child(Kit.heading(Kit.t("inst.black_market")))
		for q in x.black_market:
			add_child(Kit.told([Kit.wide(Kit.text(q.name, 15)), Kit.number(I18n.money(q.year, x.currency), Look.RED)], "black_market"))
	if not x.payouts.is_empty():
		add_child(Kit.heading(Kit.t("inst.payouts")))
		for q in x.payouts:
			add_child(Kit.para(str(q.get("name", "")), 15))

func _one(i: Dictionary) -> Control:
	var c := Kit.col(5)
	var box := Kit.col(8)
	var topic := "institution." + str(i.id)
	var head := Kit.row([Kit.wide(Kit.term(str(i.name).left(1).to_upper() + str(i.name).substr(1), topic, 16, Look.TEXT, Look.ui_bold))])
	if Game.can_act():
		head.add_child(Cards.skip(Kit.button(Kit.t("inst.change"), func() -> void:
			if box.get_child_count() > 0:
				Kit.clear(box)
			else:
				_editor(i, box))))
	c.add_child(head)
	c.add_child(Kit.para(Kit.t("inst.now", {"provider": i.now.provider_name, "funding": i.now.funding_name, "access": i.now.access_name}), 14, Look.TEXT_DIM))
	if i.before != null and i.until != null:
		c.add_child(Kit.para(Kit.t("inst.moving", {"date": I18n.date(int(i.until))}), 14, Look.AMBER))
	if absf(i.service - 1.0) > 0.02:
		c.add_child(Kit.meter(Kit.t("inst.service"), clampf(i.service, 0, 1), Look.GREEN if i.service > 0.9 else Look.RED, Kit.t("inst.service.about"), topic))
	if i.disorder > 0.02:
		c.add_child(Kit.meter(Kit.t("inst.disorder"), i.disorder, Look.RED, "", "institution_disorder/" + str(i.id)))
	var out: Array = i.covered.filter(func(g: Dictionary) -> bool: return g.value < 0.7)
	if not out.is_empty():
		c.add_child(Cards.attach(Kit.para(Kit.t("inst.left_out", {"who": ", ".join(out.map(func(g: Dictionary) -> String: return "%s (%s)" % [g.name, I18n.percent(g.value, 0)]))}), 14, Look.TEXT_DIM), topic))
	c.add_child(box)
	return c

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
