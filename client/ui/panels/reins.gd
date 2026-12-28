class_name Reins
extends RefCounted


static func _moods() -> Dictionary:
	return {"calm": Look.TEXT_DIM, "uneasy": Look.AMBER, "angry": Look.AMBER, "breaking": Look.RED}

static func do(p: PanelBase, action: String, params: Dictionary) -> void:
	var r: Dictionary = await Game.act("cabinet." + action, params)
	if r.ok and is_instance_valid(p) and p.is_inside_tree():
		p.reload()

static func _press(p: PanelBase, label: String, action: String, params: Dictionary, primary := false) -> Button:
	var b := Kit.button(label, func() -> void: do(p, action, params), primary)
	b.disabled = not Game.can_act()
	Cards.attach(b, "action.cabinet." + action, "", params)
	return b

static func first(s: String) -> String:
	return s.left(1).to_upper() + s.substr(1)

static func choice(list: Array, now: String, f: Callable, width := 150) -> OptionButton:
	var o := OptionButton.new()
	for i in list.size():
		o.add_item(str(list[i].name))
		o.set_item_metadata(i, str(list[i].id))
		if str(list[i].id) == now:
			o.select(i)
	o.custom_minimum_size.x = width
	o.disabled = not Game.can_act()
	o.item_selected.connect(func(i: int) -> void: f.call(str(o.get_item_metadata(i))))
	return o

static func _figure(who: Variant, office: String, id: String, size := 46) -> Control:
	var c := Kit.col(0)
	if who == null:
		c.add_child(Kit.term(Kit.t("ui.vacant"), "office." + id, 16, Look.AMBER))
	else:
		c.add_child(Kit.entity(str(who.ref), str(who.name), 16))
	c.add_child(Kit.dim(office, 13))
	return Kit.row([Portrait.of(who, size), c], 10) if who != null else c

static func fields(p: PanelBase) -> void:
	var g: Variant = await p.get_data("cabinet.overview")
	if g == null:
		return
	p.add(Cards.attach(Kit.para(Kit.t("ui.reins.about"), 15, Look.TEXT_DIM), "delegation"))
	var all := Kit.flow([Kit.term(Kit.t("ui.reins.all"), "delegation", 15, Look.TEXT_DIM)], 6)
	for k in ["mine", "ask", "run", "usual"]:
		all.add_child(_press(p, Kit.t("ui.reins.all." + k), "all", {"rein": k}))
	p.add(all)
	p.section(Kit.t("ui.reins.priorities"), "government_priorities")
	_priorities(p, g)
	p.section(Kit.t("ui.reins.fields"), "delegation")
	for f in g.fields:
		p.add(_field(p, g, f))
	p.section(Kit.t("ui.reins.orders"), "cabinet_orders")
	_orders(p, g)
	p.section(Kit.t("ui.reins.reserve"), "cabinet_reserve")
	var held := Kit.flow([Cards.attach(Kit.text(Kit.t("ui.reins.reserve_now", {"n": I18n.num(g.reserve, 0), "of": I18n.num(g.capital, 0)}), 15), "cabinet_reserve")], 8)
	for n in [0, 10, 20, 40]:
		held.add_child(_press(p, str(n), "reserve", {"value": n}, int(g.reserve) == n))
	p.add(held)

static func _priorities(p: PanelBase, g: Dictionary) -> void:
	var line := Kit.flow([], 10)
	var ranks: Array = [{"id": "", "name": Kit.t("ui.reins.none")}] + g.ranks
	var now: Array = g.priorities.duplicate()
	for k in 3:
		var set_rank := func(id: String) -> void:
			var next: Array = now.duplicate()
			while next.size() <= k:
				next.append("")
			next[k] = id
			var q := {}
			var names := ["first", "second", "third"]
			for x in next:
				if x != "" and not q.values().has(x):
					q[names[q.size()]] = x
			do(p, "priorities", q)
		line.add_child(Kit.row([Kit.number("%d." % (k + 1), Look.TEXT_DIM, 18, "government_priorities"), choice(ranks, now[k] if k < now.size() else "", set_rank, 170)], 5))
	p.add(line)

static func _field(p: PanelBase, g: Dictionary, f: Dictionary) -> Control:
	var c := Kit.col(7)
	var head := Kit.col(0)
	head.add_child(Kit.term(first(f.name), "cabinet_field." + str(f.id), 18, Look.TEXT, Look.ui_bold))
	head.add_child(Kit.para(f.about, 13, Look.TEXT_DIM))
	c.add_child(Kit.row([Kit.wide(head), choice(g.reins, f.rein, func(r: String) -> void: do(p, "field", {"field": f.id, "rein": r}))]))
	var line := Kit.row([Kit.wide(_figure(f.who, f.office_name, str(f.office)))], 12)
	var skill := Kit.col(2)
	skill.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	skill.add_child(Kit.dim(Kit.t("ui.reins.skill"), 13))
	skill.add_child(Kit.bar(f.skill, Look.BLUE, 8, 90))
	line.add_child(Cards.attach(skill, "office_competence/" + str(f.office)))
	if f.mood != "calm":
		line.add_child(Cards.attach(Kit.text(f.mood_name, 14, _moods()[f.mood]), "cabinet_strain"))
	c.add_child(line)
	if f.open > 0:
		c.add_child(Cards.attach(Kit.text(Kit.t("ui.reins.waiting", {"n": int(f.open)}), 15, Look.AMBER), "cabinet_matters"))
	for x in f.pins:
		c.add_child(Kit.row([Cards.attach(Kit.para("%s %s" % [Kit.t("ui.reins.pinned"), x.name], 14), "cabinet_pin/" + str(x.lever)), Kit.text(str(x.value), 14, Look.TEXT, Look.condensed_bold), _press(p, Kit.t("ui.reins.release"), "release", {"lever": x.lever})], 8))
	for x in f.orders:
		c.add_child(Cards.attach(Kit.para("%s %s" % [Kit.t("ui.reins.ordered"), x.text], 14, Look.TEXT_DIM), "cabinet_orders"))
	for d in f.last:
		c.add_child(Kit.row([Kit.fixed(Kit.term(I18n.date(int(d.date)), "cabinet_deed/%d" % int(d.id), 13, Look.TEXT_DIM), 104), Cards.attach(Kit.para(RichCard.plain(deed_text(d)), 14, Look.TEXT_DIM), "cabinet_deed/%d" % int(d.id))], 8))
	return Kit.card(c)

static func deed_text(d: Dictionary) -> String:
	return str(d.text) if str(d.text) != "" else str(d.title)

static func _orders(p: PanelBase, g: Dictionary) -> void:
	for x in g.orders:
		p.add(Kit.row([Cards.attach(Kit.para(first(x.text), 16), "cabinet_orders"), _press(p, Kit.t("ui.reins.lift"), "lift", {"id": x.id})], 8))
	p.add(Kit.dim(Kit.t("ui.reins.add"), 14))
	var more := Kit.flow([], 6)
	for x in g.presets:
		if x.on:
			continue
		if x.scaled:
			var b := Kit.button(x.text, func() -> void: Game.open_panel.emit("action", {"action": "cabinet.instruct", "params": {"order": x.id, "value": x.value}}))
			b.disabled = not Game.can_act()
			more.add_child(Cards.attach(b, "action.cabinet.instruct", "", {"order": x.id, "value": x.value}))
		else:
			more.add_child(_press(p, x.text, "instruct", {"order": x.id}))
	p.add(more)

static func weighing(list: Array) -> Control:
	var c := Kit.col(4)
	for x in list:
		var v := float(x.value)
		if absf(v) < 0.0005:
			continue
		var how := ("for" if v > 0 else "against") + (".strong" if absf(v) > 0.2 else ".clear" if absf(v) > 0.06 else ".slight")
		c.add_child(Kit.row([Kit.para(str(x.text), 15), Kit.signed_bar(clampf(v * 2.0, -1.0, 1.0)), Kit.fixed(Kit.text(Kit.t("ui.weigh." + how), 14, Look.score(signf(v))), 122)]))
	return c

static func _cost(x: Dictionary) -> Control:
	var out := Kit.flow([], 14)
	if x.cost.capital > 0:
		out.add_child(Kit.term(Kit.t("ui.reins.capital", {"n": I18n.num(x.cost.capital, 0)}), "capital", 14, Look.TEXT_DIM))
	if x.cost.money > 0:
		out.add_child(Kit.term(I18n.local(x.cost.money), "treasury", 14, Look.TEXT_DIM))
	if x.get("success") != null:
		out.add_child(Kit.text(Kit.t("ui.reins.odds", {"p": I18n.percent(x.success, 0)}), 14, Look.TEXT_DIM))
	return out

static func report(p: PanelBase) -> void:
	var back := int(p.args.get("back", 0))
	var g: Variant = await p.get_data("cabinet.report", {"back": back})
	if g == null:
		return
	var turn := func(to: int) -> void:
		p.args["back"] = clampi(to, 0, 36)
		p.reload()
	var older := Kit.button("‹", func() -> void: turn.call(back + 1))
	var newer := Kit.button("›", func() -> void: turn.call(back - 1))
	newer.disabled = back == 0
	p.add(Kit.row([Cards.skip(older), Kit.wide(Kit.term(Kit.t("ui.report.title", {"date": I18n.date(int(g.month))}), "cabinet_report/%d" % back, 20, Look.TEXT, Look.serif_bold)), Cards.skip(newer)]))
	if g.fields.is_empty() and g.silent.is_empty():
		p.add(Kit.para(Kit.t("ui.report.none"), 16, Look.TEXT_DIM))
	if not g.silent.is_empty():
		p.section(Kit.t("ui.report.silent"), "cabinet_matters")
		for m in g.silent:
			p.add(Cards.attach(Kit.para("%s – %s" % [RichCard.plain(deed_text(m)), m.state_name], 15), "cabinet_matter/%d" % int(m.id)))
	for f in g.fields:
		var c := Kit.col(8)
		c.add_child(Kit.row([Kit.wide(_figure(f.who, f.office_name, str(f.office))), Kit.term(first(f.name), "cabinet_field." + str(f.id), 15, Look.TEXT_DIM, Look.caps)]))
		for d in f.deeds:
			c.add_child(Kit.line())
			c.add_child(Cards.attach(Kit.para(d.title, 16, Look.TEXT, Look.ui_bold), "cabinet_deed/%d" % int(d.id)))
			if str(d.text) != "":
				c.add_child(Cards.rich(d.text))
			for x in d.details:
				c.add_child(Cards.attach(Kit.para("– " + str(x), 14, Look.TEXT_DIM), "cabinet_deed/%d" % int(d.id)))
			c.add_child(Cards.attach(weighing(d.reasons), "cabinet_deed/%d" % int(d.id)))
			if d.by != "holder":
				c.add_child(Kit.dim(first(d.by_name), 13))
			if d.get("said") != null and str(d.said) != "":
				c.add_child(Kit.para(d.said, 14, Look.TEXT_DIM, Look.serif_italic))
			c.add_child(_cost(d))
		for x in f.protests:
			c.add_child(Kit.line())
			c.add_child(Cards.attach(Kit.para("%s%s" % [x.text, ": " + str(x.lever) if str(x.lever) != "" else ""], 15, Look.AMBER), "cabinet_strain"))
			if not x.expect.is_empty():
				c.add_child(Cards.attach(weighing(x.expect), "cabinet_strain"))
		p.add(Kit.card(c))
	if not g.quiet.is_empty():
		p.add(Kit.dim(Kit.t("ui.report.quiet", {"list": ", ".join(g.quiet)}), 14))
