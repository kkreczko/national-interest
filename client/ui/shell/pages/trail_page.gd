class_name TrailPage
extends RefCounted

static func _t(key: String, args := {}) -> String:
	return Kit.t("ui.trail." + key, args)

static func _days(n: float) -> String:
	return I18n.count("ui.trail.days", int(n), {"n": int(n)})

static func fill(p: PanelBase) -> void:
	var g: Variant = await p.get_data("politics.trail")
	if g == null:
		return
	if g.vote == null:
		p.add(Kit.para(_t("none"), 16))
		return
	var left := maxi(int(g.vote.months), 0)
	p.add(Poster.lead(str(left), I18n.count("ui.trail.lead", left, {"what": g.vote.name, "date": I18n.date(int(g.vote.date))}), 0, 0, "next_election"))
	if g.phase == "far":
		p.add(Cards.attach(Kit.para(_t("far", {"n": I18n.count("ui.trail.months", left, {"n": left}), "ahead": int(g.ahead), "months": int(g.months)}), 16), "next_election"))
		return
	p.add(Poster.note(_t("about")))
	var ours: Dictionary = {}
	for x: Dictionary in g.parties:
		if g.own != null and int(x.party.id) == int(g.own):
			ours = x
	if not ours.is_empty():
		_ours(p, g, ours)
		_spots(p, g, ours)
	_standing(p, g)
	_debate(p, g, ours)
	_rivals(p, g)

static func _standing(p: PanelBase, g: Dictionary) -> void:
	p.section(_t("standing"))
	p.add(Poster.note(_t("standing.about")))
	var rows: Array = []
	for x: Dictionary in g.parties:
		var name := Kit.wide(Kit.para(str(x.party.name), 15))
		name.tooltip_text = _t("word", {"kept": int(x.word[0]), "broken": int(x.word[1])})
		var gone := float(x.moved)
		rows.append({"mine": g.own != null and int(x.party.id) == int(g.own), "cells": [Kit.row([AssemblyPage.block(x.party, 14.0), name], 8), _cell(x, I18n.percent(x.share, 1), "share", x.share, "percent", {"facts": [_from(x)]}), _cell(x, SwayPage.points(gone), "moved", gone, "signed", {"good": 1}, Look.score(signf(gone)) if absf(gone) >= 0.00005 else Look.TEXT_DIM), _cell(x, I18n.percent(x.credit, 0), "credit", x.credit, "percent0", {"good": 1, "facts": [PageCards.fact("kept", float(x.word[0]), "number1"), PageCards.fact("broken", float(x.word[1]), "number1")]}), _cell(x, I18n.num(x.days, 0), "days", x.days, "number", {"facts": [PageCards.fact("days_all", float(g.days), "number")]})], "by": [str(x.party.name), float(x.share), gone, float(x.credit), float(x.days)]})
	p.add(Ledger.of([{"name": _t("table.party")}, {"name": _t("table.share"), "wide": 74.0, "figure": true, "topic": PageCards.head("trail.share")}, {"name": _t("table.moved"), "wide": 78.0, "figure": true, "topic": PageCards.head("trail.moved")}, {"name": _t("table.word"), "wide": 96.0, "figure": true, "topic": PageCards.head("trail.credit")}, {"name": _t("table.days"), "wide": 66.0, "figure": true, "topic": PageCards.head("trail.days")}], rows, 1))

static func _from(x: Dictionary) -> Dictionary:
	return PageCards.fact("moved", float(x.moved), "signed", PageCards.topic("trail.moved", str(x.party.ref)))

static func _cell(x: Dictionary, words: String, id: String, value: Variant, unit: String, more := {}, tone := Look.TEXT) -> Control:
	return PageCards.cell(words, "trail." + id, str(x.party.ref), value, unit, more, {"who": str(x.party.name)}, tone)

static func _spot(r: Dictionary, words: String, id: String, value: Variant, unit: String, more := {}) -> Control:
	return PageCards.cell(words, "trail." + id, str(r.ref), value, unit, more, {"who": str(r.name)})

static func _stand(s: Dictionary) -> Control:
	var c := Kit.col(4)
	c.add_child(Cards.attach(Kit.para(Poster.capital(str(s.text)), 16, Look.TEXT, Look.ui_medium), MandatePage._of(s.ops, "pledge")))
	for side: Array in [["gains", 1.0], ["loses", -1.0]]:
		var list: Array = s.groups.filter(func(x: Dictionary) -> bool: return float(x.value) * side[1] > 0.0)
		if list.is_empty():
			continue
		list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return absf(a.value) > absf(b.value))
		var row := Kit.flow([Cards.skip(Kit.text(_t(side[0]), 13, Look.score(side[1])))], 12)
		for x: Dictionary in list.slice(0, 5):
			var who := Kit.row([Sign.of(Emblems.of(Emblems.GROUPS, x.id, "man"), 18, Look.TEXT), Kit.text(str(x.name), 14, Look.TEXT_DIM)], 5)
			who.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
			row.add_child(Cards.attach(who, "group." + str(x.id)))
		c.add_child(row)
	return c

static func _ours(p: PanelBase, g: Dictionary, x: Dictionary) -> void:
	p.section(_t("ours", {"party": x.party.name}), "action.politics.campaign_promise")
	if x.stands.is_empty():
		p.add(Kit.para(_t("ours.none"), 15))
	for s: Dictionary in x.stands:
		p.add(Kit.card(_stand(s)))
	p.add(Poster.note(_t("ours.room", {"n": int(g.open), "k": x.stands.size()})))
	if x.stands.size() < int(g.open):
		p.offer([Panels.act("politics.campaign_promise", {}, _t("promise"))])

static func _spots(p: PanelBase, g: Dictionary, x: Dictionary) -> void:
	p.section(_t("map"), "action.politics.tour")
	var free := float(g.left)
	p.add(Poster.note(_t("map.about", {"n": _days(free), "step": int(g.step)}) if free >= 1.0 else _t("map.done")))
	var rows: Array = []
	for r: Dictionary in g.regions:
		var own := 0.0
		var other := 0.0
		for d: Array in r.days:
			if int(d[0]) == int(g.own):
				own += float(d[1])
			else:
				other += float(d[1])
		var best: String = str(r.best.name) if r.best != null else _t("everybody")
		var preset := {"region": r.ref, "days": mini(int(g.step), int(free))}
		if r.best != null:
			preset["group"] = r.best.id
		var acts: Array = [Panels.act("politics.tour", preset, _t("region.go"))] if free >= 1.0 and not x.stands.is_empty() and Game.can_act() else []
		rows.append({"cells": [Kit.term(str(r.name), str(r.ref), 15), _spot(r, I18n.percent(r.share, 0), "region_share", r.share, "percent0", {"facts": [PageCards.fact("voters", float(r.voters), "people")]}), _spot(r, I18n.num(own, 0), "region_days", own, "number"), _spot(r, I18n.num(other, 0), "region_rivals", other, "number"), _spot(r, I18n.percent(r.heard, 0), "heard", r.heard, "percent0"), Cards.attach(Kit.para(best if float(r.gain) > 0.0 else "", 14, Look.TEXT_DIM), "group." + str(r.best.id) if r.best != null else PageCards.head("trail.best")), _spot(r, "+" + I18n.num(float(r.gain) * 1000.0, 0) if float(r.gain) > 0.0 else "–", "gain", float(r.gain) * 1000.0, "number", {"facts": [PageCards.fact("step", float(g.step), "number"), PageCards.said("best", best)], "levers": [PageCards.lever("politics.tour", preset)]})], "by": [str(r.name), float(r.share), own, other, float(r.heard), best, float(r.gain)], "wrap": func(line: Control) -> Control: return p.pick(line, str(r.ref), str(r.name), acts)})
	p.add(Ledger.of([{"name": Kit.t("ui.region")}, {"name": _t("region.share"), "wide": 62.0, "figure": true, "topic": PageCards.head("trail.region_share")}, {"name": _t("region.days"), "wide": 40.0, "figure": true, "topic": PageCards.head("trail.region_days")}, {"name": _t("region.rivals"), "wide": 50.0, "figure": true, "topic": PageCards.head("trail.region_rivals")}, {"name": _t("region.heard"), "wide": 62.0, "figure": true, "topic": PageCards.head("trail.heard")}, {"name": _t("region.best"), "wide": 116.0, "topic": PageCards.head("trail.best")}, {"name": _t("region.gain"), "wide": 58.0, "figure": true, "topic": PageCards.head("trail.gain")}], rows, 6))

static func _debate(p: PanelBase, g: Dictionary, ours: Dictionary) -> void:
	p.section(_t("debate"), "action.politics.debate")
	if g.debate != null:
		p.add(PageCards.give(Kit.para(_t("debate.past"), 13, Look.TEXT_DIM), "trail.view", "all", g.view, "percent0"))
		var most: float = g.debate.parties.reduce(func(n: float, x: Dictionary) -> float: return maxf(n, float(x.seen)), 1e-6)
		for x: Dictionary in g.debate.parties:
			var gain := float(x.gain) if x.gain != null else 0.0
			p.add(Kit.row([AssemblyPage.block(x.party), Kit.fixed(Kit.text(str(x.party.short), 16, Look.TEXT, Look.ui_bold), 62), Kit.wide(ScaleBar.of([[float(x.seen), AssemblyPage.tone(x.party)]], most, [], 14.0)), Kit.fixed(_cell(x, I18n.percent(x.seen, 0), "seen", x.seen, "percent0", {"facts": [PageCards.fact("view", float(g.view), "percent0", PageCards.topic("trail.view", "all"))]}), 48), Kit.fixed(_cell(x, SwayPage.points(gain), "debate_gain", gain, "signed", {"good": 1}, Look.score(signf(gain))), 58)], 10))
		return
	p.add(PageCards.give(Kit.para(_t("debate.about", {"view": I18n.percent(g.view, 0)}), 15), "trail.view", "all", g.view, "percent0"))
	var row := Kit.flow([], 18)
	for x: Dictionary in g.parties:
		if x.leader != null:
			row.add_child(Kit.fixed(Kit.row([AssemblyPage.block(x.party, 14.0), Kit.entity(str(x.leader.ref), str(x.leader.name), 15), PageCards.give(Kit.text(_t("debate.speech", {"n": I18n.num(float(x.leader.speech) * 100.0, 0)}), 13, Look.TEXT_DIM), "trail.speech", str(x.leader.ref), float(x.leader.speech) * 100.0, "number", {"facts": [PageCards.said("leads", str(x.party.name), str(x.party.ref))]}, {"who": str(x.leader.name)})], 6), 222))
	p.add(row)
	if not ours.is_empty():
		p.add(Kit.para(_t("debate.stay" if g.away else "debate.go"), 15, Look.TEXT, Look.ui_medium))
		p.offer([Panels.act("politics.debate", {"attend": bool(g.away)}, _t("debate.join" if g.away else "debate.skip"))])

static func _rivals(p: PanelBase, g: Dictionary) -> void:
	p.section(_t("rivals"))
	var some := false
	for x: Dictionary in g.parties:
		if g.own != null and int(x.party.id) == int(g.own) or x.stands.is_empty() and x.stops.is_empty():
			continue
		some = true
		var c := Kit.col(8)
		c.add_child(Kit.row([AssemblyPage.block(x.party), Kit.term(str(x.party.name), str(x.party.ref), 17, Look.TEXT, Look.ui_bold)], 10))
		for s: Dictionary in x.stands:
			c.add_child(_stand(s))
		if not x.stops.is_empty():
			var stops: Array = x.stops.duplicate()
			stops.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.days > b.days)
			var most: Array = stops.slice(0, 3).map(func(s: Dictionary) -> String: return "%s (%s)" % [s.name, str(s.group.name) if s.group != null else _t("everybody")])
			var places: Array = stops.slice(0, 6).map(func(s: Dictionary) -> Dictionary: return {"name": "%s (%s)" % [s.name, str(s.group.name) if s.group != null else _t("everybody")], "value": s.days})
			c.add_child(PageCards.give(Kit.para(_t("stops", {"n": int(x.days), "list": ", ".join(most)}), 14, Look.TEXT_DIM), "trail.days", str(x.party.ref), x.days, "number", {"facts": [PageCards.fact("days_all", float(g.days), "number")], "parts": PageCards.parts(places, float(x.days))}, {"who": str(x.party.name)}))
		p.add(Kit.card(c))
	if not some:
		p.add(Kit.para(_t("rivals.none"), 15))
