class_name CallList
extends RefCounted

const LEVELS := ["usual", "tray", "notice", "stop"]

static func fill(p: PanelBase) -> void:
	var g: Variant = await p.get_data("cabinet.inbox")
	var old: Variant = await p.get_data("cabinet.matters")
	if g == null or old == null:
		return
	p.add(Cards.attach(Kit.para(Kit.t("ui.inbox.about"), 15, Look.TEXT_DIM), "cabinet_matters"))
	if g.calls.is_empty():
		p.add(Kit.para(Kit.t("ui.matters.none"), 16))
	for x in g.calls:
		p.add(_line(x))
	if not old.closed.is_empty():
		p.section(Kit.t("ui.matters.closed"))
		for m in old.closed:
			p.add(Kit.row([Kit.fixed(Kit.term(I18n.date(int(m.closed)) if m.closed != null else "", "cabinet_matter/%d" % int(m.id), 13, Look.TEXT_DIM), 104), Cards.attach(Kit.para(RichCard.plain(Reins.deed_text(m)), 14), "cabinet_matter/%d" % int(m.id)), Kit.fixed(Kit.term(m.state_name, "cabinet_matter/%d" % int(m.id), 13, Look.TEXT_DIM), 190)], 8))
	p.section(Kit.t("ui.inbox.kinds"))
	p.add(Kit.para(Kit.t("ui.inbox.kinds_about"), 14, Look.TEXT_DIM))
	for k in g.classes:
		p.add(_kind(p, k))

static func _line(x: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.row([Kit.wide(CallSheet.asker(x, 40)), CallSheet.due(x)]))
	c.add_child(Cards.attach(Kit.para(RichCard.plain(str(x.title)), 17, Look.TEXT, Look.ui_bold), "cabinet_call/" + str(x.id)))
	c.add_child(Kit.row([Kit.wide(Kit.para(Kit.t("ui.inbox.handled") if x.handled else str(x.class_name), 14, Look.BLUE if x.handled else Look.TEXT_DIM)), Cards.attach(Kit.button(Kit.t("ui.inbox.open"), func() -> void: Game.open_panel.emit("inbox", {"call": x.id}), not x.handled), "cabinet_call/" + str(x.id))]))
	return Kit.card(c)

static func _kind(p: PanelBase, k: Dictionary) -> Control:
	var words := Kit.col(0)
	words.add_child(Kit.term(Reins.first(str(k.name)), "cabinet_class." + str(k.id), 16, Look.TEXT, Look.ui_bold))
	words.add_child(Kit.para(str(k.about), 13, Look.TEXT_DIM))
	var c := Kit.col(5)
	var levels := LEVELS.map(func(l: String) -> Dictionary: return {"id": l, "name": Kit.t("ui.inbox.level." + l) if l != "usual" else Kit.t("ui.inbox.level.usual", {"level": Kit.t("ui.inbox.level." + str(k.usual))})})
	c.add_child(Kit.row([Kit.wide(words), Reins.choice(levels, str(k.level) if k.level != null else "usual", func(l: String) -> void: Reins.do(p, "interrupt", {"class": k.id, "level": l}), 210)]))
	if str(k.field) != "":
		var on := CheckButton.new()
		on.text = Kit.t("ui.inbox.leave", {"field": k.field_name})
		on.button_pressed = k.left
		on.disabled = not Game.can_act()
		on.toggled.connect(func(v: bool) -> void: Reins.do(p, "leave", {"class": k.id, "on": v}))
		Cards.attach(on, "action.cabinet.leave", "", {"class": k.id, "on": not k.left})
		c.add_child(on)
	return Kit.card(c)
