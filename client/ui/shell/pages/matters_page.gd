class_name MattersPage
extends RefCounted

const LEVELS := ["usual", "tray", "notice", "stop"]

static func fill(p: PanelBase) -> void:
	var g: Variant = await p.get_data("cabinet.inbox")
	var old: Variant = await p.get_data("cabinet.matters")
	if g == null or old == null:
		return
	p.add(Poster.lead(str(g.calls.size()), I18n.count("shell.matters.lead", g.calls.size()) if not g.calls.is_empty() else Kit.t("ui.matters.none"), 0, 0, "cabinet_matters"))
	if not g.calls.is_empty():
		p.add(Poster.note(Kit.t("shell.matters.squares")))
	for x in g.calls:
		p.add(_line(x))
	if not old.closed.is_empty():
		p.section(Kit.t("ui.matters.closed"))
		for m in old.closed:
			var words := Kit.col(0)
			words.add_child(Kit.para(RichCard.plain(Reins.deed_text(m)), 15))
			words.add_child(Kit.dim("%s · %s" % [I18n.date(int(m.closed)) if m.closed != null else "", m.state_name], 13))
			p.add(Cards.attach(words, "cabinet_matter/%d" % int(m.id)))
	p.section(Kit.t("ui.inbox.kinds"))
	p.add(Kit.para(Kit.t("ui.inbox.kinds_about"), 14, Look.TEXT_DIM))
	for k in g.classes:
		p.add(_kind(p, k))

static func _line(x: Dictionary) -> Control:
	var topic := "cabinet_call/" + str(x.id)
	var words := Kit.col(3)
	var whose := Desk.whose(x)
	var kind := Reins.first(str(x.class_name))
	words.add_child(Kit.dim(whose if whose == kind else "%s · %s" % [whose, x.class_name], 13))
	words.add_child(Kit.para(RichCard.plain(str(x.title)), 18, Look.TEXT, Look.ui_bold))
	if Desk.gist(x) != "":
		words.add_child(Kit.para(Desk.gist(x), 14, Look.TEXT_DIM))
	words.add_child(Kit.row([Months.of(int(x.left)), Kit.text(I18n.date(int(x.due)), 13, Look.RED if x.left <= 1 else Look.TEXT_DIM)], 8))
	if x.handled:
		words.add_child(Kit.dim(Kit.t("ui.inbox.handled"), 14))
	var b := Kit.button(Kit.t("ui.inbox.open"), func() -> void: Game.open_panel.emit("inbox", {"call": x.id}), not x.handled)
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return Cards.attach(Kit.card(Kit.row([Desk.face(x, 60), Kit.wide(words), b], 16)), topic)

static func _kind(p: PanelBase, k: Dictionary) -> Control:
	var words := Kit.col(0)
	words.add_child(Cards.attach(Kit.para(Poster.capital(str(k.name)), 16, Look.TEXT, Look.ui_medium), "cabinet_class." + str(k.id)))
	words.add_child(Kit.para(str(k.about), 13, Look.TEXT_DIM))
	var levels := LEVELS.map(func(l: String) -> Dictionary: return {"id": l, "name": Kit.t("ui.inbox.level." + l) if l != "usual" else Kit.t("ui.inbox.level.usual", {"level": Kit.t("ui.inbox.level." + str(k.usual))})})
	var c := Kit.col(2)
	c.add_child(Kit.row([Kit.wide(words), Reins.choice(levels, str(k.level) if k.level != null else "usual", func(l: String) -> void: Reins.do(p, "interrupt", {"class": k.id, "level": l}), 210)], 14))
	if str(k.field) != "":
		var on := CheckButton.new()
		on.text = Kit.t("ui.inbox.leave", {"field": k.field_name})
		on.button_pressed = k.left
		on.disabled = not Game.can_act()
		on.toggled.connect(func(v: bool) -> void: Reins.do(p, "leave", {"class": k.id, "on": v}))
		Cards.attach(on, "action.cabinet.leave", "", {"class": k.id, "on": not k.left})
		c.add_child(on)
	c.add_child(Kit.line())
	return c
