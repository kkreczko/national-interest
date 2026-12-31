class_name DealsPage
extends RefCounted

const CHAPTERS := 5
const WORLD := 12

static func fill(p: PanelBase) -> void:
	var g: Variant = await p.get_data("nations.deals")
	if g == null:
		return
	var votes: Variant = await p.get_data("politics.ratifying") if not g.talks.is_empty() else []
	if votes == null:
		return
	p.add(Cards.skip(Poster.lead(str(g.talks.size()), I18n.count("ui.deals.lead", g.talks.size()))))
	if g.union != null:
		p.add(Cards.attach(Kit.para(Kit.t("ui.deals.union", {"union": g.union.title}), 17, Look.TEXT, Look.ui_medium), "bloc_membership"))
	else:
		p.add(Poster.note(Kit.t("ui.deals.course")))
		if Game.can_act():
			p.add(Poster.actions([Panels.act("nations.treaty", {"kind": "free_trade"}, Kit.t("ui.deals.open"))]))
	for t in g.talks:
		var sides: Array = votes.filter(func(x: Dictionary) -> bool: return int(x.with) == int(t.with))
		p.add(_talks(t, sides[0].sides if not sides.is_empty() else []))
	p.section(Kit.t("ui.deals.force"), "free_trade")
	if g.force.is_empty():
		p.add(Poster.note(Kit.t("ui.deals.force.none")))
	else:
		p.add(_force(g.force))
		p.add(Poster.note(Kit.t("ui.deals.force.note")))
	if not g.world.is_empty():
		p.section(Kit.t("ui.deals.world"), "free_trade")
		var list: Array = g.world.duplicate()
		list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return int(a.since) > int(b.since))
		for t in list.slice(0, WORLD):
			p.add(_other(t))
		if list.size() > WORLD:
			p.add(Poster.note(Kit.t("shell.world.more", {"n": list.size() - WORLD})))

static func stage(t: Dictionary) -> String:
	if t.refused != null:
		return Kit.t("ui.deals.refused", {"country": Game.country_name(int(t.refused.by)), "date": I18n.date(int(t.refused.since))})
	if t.agreed != null:
		return Kit.t("ui.deals.agreed", {"date": I18n.date(int(t.agreed))})
	return Kit.t("ui.deals.month", {"n": int(t.done), "of": int(t.work)})

static func _talks(t: Dictionary, sides: Array) -> Control:
	var c := Kit.col(10)
	var id := int(t.with)
	var head := Kit.row([ForeignPage.whole(id, 19), Kit.term(Poster.capital(str(t.kind.name)), "treaty." + str(t.kind.id), 15, Look.TEXT_DIM)], 12)
	if t.secret:
		head.add_child(Kit.term(Kit.t("ui.secret"), "treaty." + str(t.kind.id), 13, Look.RED))
	c.add_child(head)
	var ink := Book.ink("world")
	if t.agreed != null or t.refused != null:
		c.add_child(Cards.skip(Kit.para(stage(t), 15, Look.TEXT, Look.ui_medium)))
	else:
		c.add_child(Cards.skip(Poster.line(Kit.t("ui.deals.progress"), ScaleBar.of([[float(t.done), ink]], maxf(float(t.work), 1.0), [], 14.0, Callable(), clampi(int(t.work), 1, 24)), "%d / %d" % [int(t.done), int(t.work)])))
	c.add_child(Poster.line(Kit.t("ui.deals.trade"), ScaleBar.of([[float(t.trade), ink]], 1.0, [], 14.0), I18n.percent(t.trade), "trade_share/%d" % id))
	c.add_child(Cards.skip(Poster.line(Kit.t("ui.deals.apart"), ScaleBar.of([[float(t.apart), ink]], 1.0, [], 14.0), I18n.percent(t.apart, 0))))
	var mine := Game.country_name(Game.me())
	c.add_child(Cards.skip(Kit.dim(Kit.t("ui.deals.table", {"ours": mine, "theirs": Game.country_name(id)}), 13)))
	for x in t.chapters.slice(0, CHAPTERS):
		c.add_child(Cards.skip(Poster.line(str(x.name), Pair.of(float(x.ours), float(x.theirs), ink), I18n.percent(x.gap, 0))))
	if t.will != null:
		c.add_child(Cards.skip(Kit.para(Kit.t("ui.deals.will" if float(t.will.value) > 0.0 else "ui.deals.unwilling", {"country": Game.country_name(id)}), 15, Look.TEXT, Look.ui_medium)))
		var two := GridContainer.new()
		two.columns = 2
		two.add_theme_constant_override("h_separation", 18)
		two.add_theme_constant_override("v_separation", 4)
		two.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for y in t.will.why:
			var r := Poster.reason(Poster.capital(str(y.text)), float(y.value))
			if r:
				two.add_child(r)
		c.add_child(Cards.skip(two))
	for s in sides:
		c.add_child(_house(s))
	if t.refused == null and Game.can_act():
		c.add_child(Poster.actions([Panels.act("nations.leave_talks", {"country": id})]))
	return Kit.card(c)

static func _house(s: Dictionary) -> Control:
	var c := Kit.col(5)
	var id := int(s.country)
	var words := Kit.t("ui.deals.assent") if s.assent else Kit.t("ui.deals.no_house") if s.get("forecast") == null else Kit.t("ui.deals.vote_on", {"date": I18n.date(int(s.bill.vote_on))}) if s.bill != null else Kit.t("ui.deals.not_tabled")
	c.add_child(Cards.skip(Kit.row([Kit.fixed(ForeignPage.whole(id, 15), 220), Kit.wide(Kit.para(words, 15, Look.TEXT_DIM))], 12)))
	var f: Variant = s.get("forecast")
	if f == null:
		return c
	c.add_child(_votes(Kit.t("shell.route.lower"), f, float(s.seats)))
	if f.get("upper") != null:
		c.add_child(_votes(str(f.upper.name), f.upper, float(f.upper.seats)))
	c.add_child(Cards.skip(Poster.line(Kit.t("ui.chance"), ScaleBar.of([[float(f.chance), Look.TEXT]], 1.0, [0.5], 12.0), I18n.percent(f.chance, 0))))
	return c

static func _votes(label: String, f: Dictionary, seats: float) -> Control:
	return Cards.skip(Poster.line(label, ScaleBar.of([[float(f.yes), Look.TEXT if f.passes else Look.fill(Look.RED)]], maxf(seats, 1.0), [float(f.needed)], 14.0, Callable(), 2), "%d / %d" % [int(f.yes), int(f.needed)]))

static func _force(list: Array) -> Control:
	var ways := {}
	for t in list:
		ways[bool(t.shared or t.union)] = true
	var rows: Array = []
	for t in list:
		var one: bool = t.with.size() == 1
		var name: Control = ForeignPage.whole(int(t.with[0]), 15) if one else Kit.col(5)
		if not one:
			name.add_child(Kit.gap(2))
			name.add_child(Kit.term(Poster.capital(str(t.title)), "treaty." + str(t.kind.id), 15, Look.TEXT, Look.ui_medium))
			name.add_child(ForeignPage.members(t.with))
			name.add_child(Kit.gap(2))
		var by := Kit.t("ui.deals.by.union" if t.shared or t.union else "ui.deals.by.own")
		var r := {"cells": [name, Poster.cell(I18n.date(int(t.since))), Poster.cell(I18n.percent(t.trade))], "by": [Game.country_name(int(t.with[0])) if one else str(t.title), float(t.since), float(t.trade)]}
		if ways.size() > 1:
			r.cells.insert(1, Cards.skip(Kit.text(by, 14, Look.TEXT_DIM)))
			r.by.insert(1, by)
		rows.append(r)
	var heads: Array = [{"name": Kit.t("ui.deals.partner")}, {"name": Kit.t("ui.deals.since"), "wide": 110.0, "figure": true}, {"name": Kit.t("ui.trade_share"), "wide": 72.0, "figure": true, "topic": "trade_share"}]
	if ways.size() > 1:
		heads.insert(1, {"name": Kit.t("ui.deals.made"), "wide": 80.0})
	return Ledger.of(heads, rows, heads.size() - 1)

static func _other(t: Dictionary) -> Control:
	var both := Kit.flow([Panels.country(int(t.sides[0]), 15), Sign.of("onward", 13, Look.TEXT_DIM), Panels.country(int(t.sides[1]), 15)], 10)
	return Cards.skip(Kit.row([Kit.wide(both, 1.3), Kit.wide(Kit.para(stage(t), 14, Look.TEXT_DIM))], 12))
