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
			p.offer([Panels.act("nations.treaty", {"kind": "free_trade"}, Kit.t("ui.deals.open"))])
	for t in g.talks:
		var sides: Array = votes.filter(func(x: Dictionary) -> bool: return int(x.with) == int(t.with))
		p.add(_talks(p, t, sides[0].sides if not sides.is_empty() else []))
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

static func _talks(p: PanelBase, t: Dictionary, sides: Array) -> Control:
	var c := Kit.col(10)
	var id := int(t.with)
	var head := Kit.row([ForeignPage.whole(id, 19), Kit.term(Poster.capital(str(t.kind.name)), "treaty." + str(t.kind.id), 15, Look.TEXT_DIM)], 12)
	if t.secret:
		head.add_child(Kit.term(Kit.t("ui.secret"), "treaty." + str(t.kind.id), 13, Look.RED))
	c.add_child(head)
	var ink := Book.ink("world")
	if t.agreed != null or t.refused != null:
		c.add_child(_progress(Kit.para(stage(t), 15, Look.TEXT, Look.ui_medium), t, [int(Game.me()), id]))
	else:
		c.add_child(_progress(Poster.line(Kit.t("ui.deals.progress"), ScaleBar.of([[float(t.done), ink]], maxf(float(t.work), 1.0), [], 14.0, Callable(), clampi(int(t.work), 1, 24)), "%d / %d" % [int(t.done), int(t.work)]), t, [int(Game.me()), id]))
	c.add_child(Poster.line(Kit.t("ui.deals.trade"), ScaleBar.of([[float(t.trade), ink]], 1.0, [], 14.0), I18n.percent(t.trade), "trade_share/%d" % id))
	var gaps: Array = t.chapters.map(func(x: Dictionary) -> Dictionary: return {"name": x.name, "value": float(x.gap) / t.chapters.size(), "topic": "policy." + str(x.policy)})
	c.add_child(PageCards.give(Poster.line(Kit.t("ui.deals.apart"), ScaleBar.of([[float(t.apart), ink]], 1.0, [], 14.0), I18n.percent(t.apart, 0)), "deal.apart", str(id), t.apart, "percent0", {"parts": PageCards.parts(gaps, float(t.apart))}, {"who": Game.country_name(id)}))
	var mine := Game.country_name(Game.me())
	c.add_child(Cards.skip(Kit.dim(Kit.t("ui.deals.table", {"ours": mine, "theirs": Game.country_name(id)}), 13)))
	for x in t.chapters.slice(0, CHAPTERS):
		c.add_child(PageCards.give(Poster.line(str(x.name), Pair.of(float(x.ours), float(x.theirs), ink), I18n.percent(x.gap, 0)), "deal.chapter", "%d.%s" % [id, x.policy], x.gap, "percent0", {"facts": [_side(mine, x.ours), _side(Game.country_name(id), x.theirs)], "levers": [_policy(x)]}, {"who": Poster.capital(str(x.name))}))
	if t.will != null:
		var will := {"good": 1, "parts": PageCards.parts(t.will.why.map(func(y: Dictionary) -> Dictionary: return {"name": y.text, "value": y.value}), float(t.will.value)), "affects": []}
		var whose := {"who": Game.country_name(id)}
		c.add_child(PageCards.give(Kit.para(Kit.t("ui.deals.will" if float(t.will.value) > 0.0 else "ui.deals.unwilling", {"country": Game.country_name(id)}), 15, Look.TEXT, Look.ui_medium), "deal.will", str(id), t.will.value, "signed", will, whose))
		var two := GridContainer.new()
		two.columns = 2
		two.add_theme_constant_override("h_separation", 18)
		two.add_theme_constant_override("v_separation", 4)
		two.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for y in t.will.why:
			var r := Poster.reason(Poster.capital(str(y.text)), float(y.value))
			if r:
				two.add_child(r)
		c.add_child(PageCards.give(two, "deal.will", str(id), t.will.value, "signed", will, whose))
	for s in sides:
		c.add_child(_house(s))
	return p.pick(Kit.card(c), "country:%d" % id, Game.country_name(id), [Panels.act("nations.leave_talks", {"country": id})] if t.refused == null and Game.can_act() else [])

static func _side(who: String, v: Variant) -> Dictionary:
	return {"name": who, "value": float(v), "unit": "percent0"}

static func _policy(x: Dictionary) -> Dictionary:
	return {"text": Poster.capital(str(x.name)), "topic": "policy." + str(x.policy), "panel": "law", "tab": "policies", "params": {"policy": x.policy}}

static func _progress(c: Control, t: Dictionary, sides: Array) -> Control:
	var facts: Array = [PageCards.fact("work", float(t.work), "months"), PageCards.said("since", I18n.date(int(t.since)))]
	if t.agreed != null:
		facts.append(PageCards.said("agreed", I18n.date(int(t.agreed))))
	return PageCards.give(c, "deal.progress", "%d.%d" % sides, t.done, "months", {"facts": facts, "affects": []}, {"who": "%s, %s" % sides.map(func(i: int) -> String: return Game.country_name(i))})

static func _house(s: Dictionary) -> Control:
	var c := Kit.col(5)
	var id := int(s.country)
	var words := Kit.t("ui.deals.assent") if s.assent else Kit.t("ui.deals.no_house") if s.get("forecast") == null else Kit.t("ui.deals.vote_on", {"date": I18n.date(int(s.bill.vote_on))}) if s.bill != null else Kit.t("ui.deals.not_tabled")
	c.add_child(PageCards.give(Kit.row([Kit.fixed(ForeignPage.whole(id, 15), 220), Kit.wide(Kit.para(words, 15, Look.TEXT_DIM))], 12), "deal.house", str(id), null, "", {"kind": "term"}, {"who": Game.country_name(id)}))
	var f: Variant = s.get("forecast")
	if f == null:
		return c
	c.add_child(_votes(Kit.t("shell.route.lower"), f, float(s.seats), id, "lower"))
	if f.get("upper") != null:
		c.add_child(_votes(str(f.upper.name), f.upper, float(f.upper.seats), id, "upper"))
	c.add_child(PageCards.give(Poster.line(Kit.t("ui.chance"), ScaleBar.of([[float(f.chance), Look.TEXT]], 1.0, [0.5], 12.0), I18n.percent(f.chance, 0)), "deal.chance", str(id), f.chance, "percent0", {"facts": [PageCards.fact("yes", float(f.yes), "number"), PageCards.fact("needed", float(f.needed), "number", "majority")]}, {"who": Game.country_name(id)}))
	return c

static func _votes(label: String, f: Dictionary, seats: float, id: int, house: String) -> Control:
	return PageCards.give(Poster.line(label, ScaleBar.of([[float(f.yes), Look.TEXT if f.passes else Look.fill(Look.RED)]], maxf(seats, 1.0), [float(f.needed)], 14.0, Callable(), 2), "%d / %d" % [int(f.yes), int(f.needed)]), "deal.votes", "%d.%s" % [id, house], f.yes, "number", {"facts": [PageCards.fact("needed", float(f.needed), "number"), PageCards.fact("seats", seats, "number")]}, {"who": "%s, %s" % [Game.country_name(id), label]})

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
		var r := {"cells": [name, Poster.cell(I18n.date(int(t.since))), Cards.attach(Kit.number(I18n.percent(t.trade), Look.TEXT, 15), "trade_share/%d" % int(t.with[0])) if one else PageCards.cell(I18n.percent(t.trade), "deal.share", "%d.%s" % [int(t.since), "_".join(t.with.map(func(i: int) -> String: return str(i)))], t.trade, "percent", {"facts": [PageCards.fact("members", t.with.size(), "number"), PageCards.said("since", I18n.date(int(t.since)))]}, {"who": str(t.title)})], "by": [Game.country_name(int(t.with[0])) if one else str(t.title), float(t.since), float(t.trade)]}
		if ways.size() > 1:
			r.cells.insert(1, Cards.attach(Kit.text(by, 14, Look.TEXT_DIM), PageCards.head("deal.by")))
			r.by.insert(1, by)
		rows.append(r)
	var heads: Array = [{"name": Kit.t("ui.deals.partner")}, {"name": Kit.t("ui.deals.since"), "wide": 110.0, "figure": true}, {"name": Kit.t("ui.trade_share"), "wide": 72.0, "figure": true, "topic": "trade_share"}]
	if ways.size() > 1:
		heads.insert(1, {"name": Kit.t("ui.deals.made"), "wide": 80.0, "topic": PageCards.head("deal.by")})
	return Ledger.of(heads, rows, heads.size() - 1)

static func _other(t: Dictionary) -> Control:
	var both := Kit.flow([Panels.country(int(t.sides[0]), 15), Sign.of("onward", 13, Look.TEXT_DIM), Panels.country(int(t.sides[1]), 15)], 10)
	return Kit.row([Kit.wide(both, 1.3), Kit.wide(_progress(Kit.para(stage(t), 14, Look.TEXT_DIM), t, [int(t.sides[0]), int(t.sides[1])]))], 12)
