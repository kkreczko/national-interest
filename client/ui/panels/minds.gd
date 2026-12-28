extends PanelBase

const BY := ["", "model", "rules"]
const KINDS := ["", "state", "cabinet", "bank", "firm", "club", "person"]

func title() -> String:
	return Kit.t("panel.minds")

func fill(_t: String) -> void:
	add(Kit.dim(Kit.t("minds.record.about"), 15))
	var whom: Variant = args.get("country")
	var one: Variant = args.get("decision")
	if one == null:
		add(Kit.flow([_pick("by", BY), _pick("kind", KINDS)], 8))
	else:
		add(Kit.button(Kit.t("minds.record.all"), func() -> void:
			args.clear()
			reload()))
	if whom != null:
		add(Kit.row([Kit.wide(Panels.country(int(whom))), Kit.button(Kit.t("minds.record.everyone"), func() -> void:
			args.erase("country")
			reload())]))
	var r: Variant = await get_data("minds.record", {"country": whom, "by": args.get("by", ""), "kind": args.get("kind", ""), "decision": one})
	if r == null:
		return
	if one != null:
		pass
	elif r.counts.is_empty():
		add(Kit.para(Kit.t("minds.record.none"), 16, Look.TEXT_DIM))
	else:
		var parts: Array = []
		for k in ["model", "off", "budget", "silent", "invalid"]:
			if r.counts.has(k):
				parts.append(Kit.t("minds.count.%s" % k, {"n": I18n.num(r.counts[k], 0)}))
		parts.append(Kit.t("minds.count.differs", {"n": I18n.num(r.differs, 0)}))
		if r.lost > 0:
			parts.append(Kit.t("minds.count.lost", {"n": I18n.num(r.lost, 0)}))
		add(Cards.skip(Kit.dim(" · ".join(parts), 14)))
		if whom == null:
			_arrived(r.answers)
	var last := -1
	for d in r.list:
		if int(d.date) != last:
			last = int(d.date)
			section(I18n.date(last))
		add(_decision(d))
	add(Cards.skip(Kit.button(Kit.t("minds.to_setup"), func() -> void: Game.open_panel.emit("settings", {"tab": "minds"}))))

func _arrived(all: Array) -> void:
	if all.is_empty():
		return
	section(Kit.t("minds.arrived"))
	add(Kit.dim(Kit.t("minds.arrived.about"), 14))
	add(_tally(I18n.date(int(all[0].date)), [all[0]]))
	if all.size() > 1:
		add(_tally(Kit.t("minds.arrived.year", {"n": I18n.num(all.size(), 0)}), all))
	add(Cards.skip(Kit.button(Kit.t("minds.arrived.change"), func() -> void: Game.open_panel.emit("settings", {"tab": "minds"}))))

func _tally(name: String, list: Array) -> Control:
	var sum := {}
	for k in ["ready", "model", "other", "missed", "late", "held", "sent", "unused", "room", "failed"]:
		sum[k] = list.reduce(func(a: float, x: Dictionary) -> float: return a + float(x[k]), 0.0)
	sum.open = float(list[0].open)
	sum.before = float(list[-1].before)
	var c := Kit.col(2)
	c.add_child(Kit.row([Kit.wide(Cards.skip(Kit.text(name, 15, Look.TEXT, Look.ui_bold))), Cards.skip(Kit.number(Kit.t("minds.arrived.ready", {"n": I18n.num(sum.ready, 0)})))]))
	for k in ["model", "room", "missed", "other"]:
		if sum.ready > 0 and (sum[k] > 0 or k == "model"):
			c.add_child(Cards.skip(Kit.text(Kit.t("minds.arrived.%s" % k, {"n": I18n.num(sum[k], 0), "percent": I18n.percent(sum[k] / sum.ready, 0)}), 14)))
	for k in ["late", "held", "before", "sent", "failed", "unused", "open"]:
		if sum[k] > 0 or k == "sent":
			c.add_child(Cards.skip(Kit.dim(Kit.t("minds.arrived.%s" % k, {"n": I18n.num(sum[k], 0)}), 14)))
	return Kit.card(c)

func _pick(key: String, all: Array) -> Control:
	var o := OptionButton.new()
	for x in all:
		o.add_item(Kit.t("minds.filter.%s.%s" % [key, x if x != "" else "all"]))
	o.select(maxi(all.find(args.get(key, "")), 0))
	o.item_selected.connect(func(i: int) -> void:
		args[key] = all[i]
		reload())
	return Cards.skip(o)

func _decision(d: Dictionary) -> Control:
	var c := Kit.col(6)
	var post: String = d.field_name if str(d.field_name) != "" else Kit.t("minds.kind.%s.one" % d.kind)
	c.add_child(Kit.row([Kit.wide(Panels.country(int(d.country))), Cards.skip(Kit.text(post, 15, Look.TEXT_DIM, Look.caps))]))
	if not str(d.actor).begins_with("country:"):
		c.add_child(Kit.entity(d.actor, d.actor_name, 15))
	var model: bool = d.by == "model"
	c.add_child(Cards.skip(Kit.text(Kit.t("minds.by.model", {"id": d.provider}) if model else Kit.t("minds.by.%s" % d.by), 14, Look.GREEN if model else Look.AMBER, Look.ui_bold)))
	if not d.open:
		c.add_child(Kit.dim(Kit.t("minds.hidden.firm" if d.kind == "firm" else "minds.hidden")))
		return Kit.card(c)
	if str(d.get("line", "")) != "":
		c.add_child(Cards.skip(Kit.para("„%s”" % d.line if I18n.lang == "pl" else "“%s”" % d.line, 15, Look.TEXT, Look.serif_italic)))
	if not model and str(d.note) != "":
		c.add_child(Cards.skip(Kit.dim(I18n.error(d.note), 13)))
	_moves(c, d.chosen, true)
	if model and d.differs:
		c.add_child(Kit.line())
		c.add_child(Kit.dim(Kit.t("minds.instead"), 14))
		_moves(c, d.rules, false)
	elif model:
		c.add_child(Kit.dim(Kit.t("minds.same"), 14))
	return Kit.card(c)

func _moves(c: Control, list: Array, full: bool) -> void:
	if list.is_empty():
		c.add_child(Kit.para(Kit.t("minds.nothing"), 15, Look.TEXT if full else Look.TEXT_DIM))
	for m in list:
		var words: String = m.text if str(m.act) == "" else "%s: %s" % [m.act, m.text]
		c.add_child(Cards.skip(Kit.para("– " + words, 15, Look.TEXT if full else Look.TEXT_DIM)))
		for x in m.details:
			c.add_child(Cards.skip(Kit.dim("   " + str(x), 14)))
		if full and str(m.reason) != "":
			c.add_child(Cards.skip(Kit.para(m.reason, 14, Look.TEXT_DIM, Look.serif_italic)))
		if m.refused != null:
			c.add_child(Cards.skip(Kit.para(Kit.t("minds.refused", {"why": I18n.error(m.refused)}), 14, Look.AMBER)))
