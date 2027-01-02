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
		p.add(_line(p, x))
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

static func _line(p: PanelBase, x: Dictionary) -> Control:
	var topic := "cabinet_call/" + str(x.id)
	var words := Kit.col(3)
	words.add_child(Kit.dim(Desk.asker(x), 13))
	words.add_child(Kit.para(RichCard.plain(str(x.title)), 18, Look.TEXT, Look.ui_bold))
	for s: Array in Desk.said(x):
		words.add_child(Kit.para(s[0], 14, s[1]))
	words.add_child(Kit.row([Months.of(int(x.left)), Kit.text(I18n.date(int(x.due)), 13, Look.RED if x.left <= 1 else Look.TEXT_DIM)], 8))
	if x.handled:
		words.add_child(Kit.dim(Kit.t("ui.inbox.handled"), 14))
	return p.pick(Cards.attach(Kit.card(Kit.row([Desk.face(x, 60), Kit.wide(words)], 16)), topic), str(x.id), RichCard.plain(str(x.title)), [{"id": "", "title": Kit.t("ui.inbox.open"), "text": "", "main": not x.handled, "run": func() -> void: Game.open_panel.emit("inbox", {"call": x.id})}])

static func _kind(p: PanelBase, k: Dictionary) -> Control:
	var words := Kit.col(0)
	words.add_child(Cards.attach(Kit.para(Poster.capital(str(k.name)), 16, Look.TEXT, Look.ui_medium), "cabinet_class." + str(k.id)))
	words.add_child(Kit.para(str(k.about), 13, Look.TEXT_DIM))
	var now := str(k.level) if k.level != null else "usual"
	var say := func(l: String) -> String: return Kit.t("ui.inbox.level." + l) if l != "usual" else Kit.t("ui.inbox.level.usual", {"level": Kit.t("ui.inbox.level." + str(k.usual))})
	var state := Kit.col(0)
	state.add_child(Cards.skip(Kit.para(Poster.capital(say.call(now)), 14, Look.TEXT, Look.ui_medium)))
	if str(k.field) != "" and k.left:
		state.add_child(Cards.skip(Kit.dim(Kit.t("ui.inbox.leave", {"field": k.field_name}), 13)))
	state.custom_minimum_size.x = 220
	state.size_flags_horizontal = Control.SIZE_FILL
	var acts: Array = []
	if Game.can_act():
		for l: String in LEVELS:
			if l != now:
				acts.append(Reins._press(p, Poster.capital(say.call(l)), "interrupt", {"class": k.id, "level": l}))
		if str(k.field) != "":
			acts.append(Reins._press(p, Kit.t("shell.matters.take" if k.left else "ui.inbox.leave", {"field": k.field_name}), "leave", {"class": k.id, "on": not k.left}))
	return p.pick(Kit.row([Kit.wide(words), state], 14), "kind:" + str(k.id), str(k.name), acts)
