class_name NightPage
extends RefCounted

static func _t(key: String, args := {}) -> String:
	return NightBook.words(key, args)

static func button(country: int, x: Dictionary, words := "") -> Control:
	return Cards.skip(Kit.button(words if words != "" else _t("open"), func() -> void: Game.open_panel.emit("night", {"country": country, "date": int(x.date), "kind": x.kind})))

static func vote(c: Control, x: Dictionary) -> Control:
	var facts: Array = [PageCards.fact("turnout", float(x.turnout), "percent")]
	if x.winner != null:
		facts.append(PageCards.said("winner", str(x.winner.name), str(x.winner.ref)))
	return PageCards.give(c, "night.vote", "%d.%s" % [int(x.date), x.kind], null, "", {"kind": "term", "facts": facts}, {"who": "%s, %s" % [x.kind_name, I18n.date(int(x.date))]})

static func past(p: PanelBase, country: int, past_list: Array) -> void:
	var kept := past_list.filter(func(x: Dictionary) -> bool: return x.get("night", false))
	if kept.is_empty():
		return
	p.section(_t("past"))
	for x: Dictionary in kept:
		var words := Kit.col(0)
		words.add_child(vote(Kit.text("%s, %s" % [x.kind_name, I18n.date(int(x.date))], 16, Look.TEXT, Look.ui_medium), x))
		if x.winner != null:
			words.add_child(Kit.row([AssemblyPage.block(x.winner, 13.0), Cards.attach(Kit.text(str(x.winner.name), 14, Look.TEXT_DIM), str(x.winner.ref))], 7))
		p.add(Kit.row([Sign.of("ballot", 28, Look.TEXT), Kit.wide(words), button(country, x)], 12))

static func entries(p: PanelBase, list: Array) -> void:
	for x: Dictionary in list:
		p.add(PageCards.give(Kit.row([Kit.fixed(Kit.text(""), 28), AssemblyPage.block(x.party, 14.0), Kit.wide(Kit.para(str(x.text), 14, Look.TEXT if int(x.seats) > 0 else Look.TEXT_DIM))], 8), "night.entry", str(x.party.ref), null, "", {"kind": "term", "facts": [PageCards.fact("seats_won", float(x.seats), "number")]}, {"who": str(x.party.name)}))

static func fill(p: PanelBase) -> void:
	var ask := {}
	for k: String in ["date", "kind"]:
		if p.args.has(k):
			ask[k] = p.args[k]
	var country := int(p.args.get("country", Game.me()))
	var g: Variant = await p.get_data("politics.elections", {"country": country})
	if g == null:
		return
	if not g.past.any(func(x: Dictionary) -> bool: return x.get("night", false)):
		p.add(Kit.para(_t("none"), 16))
		return
	var r: Variant = await p.get_data("politics.night", ask.merged({"country": country}))
	if r == null:
		return
	var b := NightBook.new()
	b.take(r)
	var best := b.side(b.last())
	var won := I18n.percent(float(b.parties[best].votes), 1)
	p.add(PageCards.give(Poster.lead(won, _t("lead", {"party": b.parties[best].party.name, "what": b.g.kind_name, "date": I18n.date(int(b.g.date)), "turnout": I18n.percent(float(b.g.turnout), 1)})), "night.won", _key(b, "lead"), b.parties[best].votes, "percent", {"facts": [PageCards.fact("turnout", float(b.g.turnout), "percent"), PageCards.fact("seats_won", float(b.parties[best].seats), "number")]}, {"who": str(b.parties[best].party.name)}))
	p.add(Poster.actions([button(country, b.g, _t("open.again"))]))
	var said: Array = b.order.filter(func(i: int) -> bool: return b.parties[i].get("entry") != null and (int(b.parties[i].seats) > 0 or float(b.parties[i].votes) >= float(b.g.threshold) * 0.5)).map(func(i: int) -> Dictionary: return {"party": b.parties[i].party, "seats": b.parties[i].seats, "text": b.parties[i].entry.text})
	if not said.is_empty():
		p.section(_t("entries"))
		entries(p, said)
	if b.g.exit != null:
		p.section(_t("fan.votes" if b.chief else "fan"))
		p.add(Poster.note(_t("fan.about", {"n": I18n.percent(float(b.g.band), 0)})))
		p.add(NightFan.make(b, 340.0, true))
		_poll(p, b)
	_moments(p, b)
	_regions(p, b)
	_places(p, b)
	past(p, country, g.past)

static func _key(b: NightBook, what: String) -> String:
	return "%d.%s.%s" % [int(b.g.date), b.g.kind, what]

static func _poll(p: PanelBase, b: NightBook) -> void:
	p.section(_t("exit"))
	var e: Dictionary = b.g.exit
	var asked: Array = [PageCards.fact("people", float(e.people), "number"), PageCards.fact("stations", float(e.stations), "number"), PageCards.fact("refused", 1.0 - float(e.answers), "percent0")]
	p.add(PageCards.give(Kit.para(_t("exit.about", {"people": I18n.num(float(e.people), 0), "stations": I18n.num(float(e.stations), 0), "refused": I18n.percent(1.0 - float(e.answers), 0)}), 15), "night.exit", _key(b, "all"), null, "", {"kind": "term", "facts": asked}))
	var rows: Array = []
	var off := 0.0
	var n := 0
	for i: int in b.order:
		var real := float(b.parties[i].votes)
		var said := float(e.votes[i])
		if real < 0.01:
			continue
		if real >= 0.04:
			off += absf(said - real)
			n += 1
		var whose := {"who": str(b.parties[i].party.name)}
		rows.append({"cells": [Kit.row([AssemblyPage.block(b.parties[i].party, 14.0), Kit.wide(Kit.para(str(b.parties[i].party.name), 15))], 8), PageCards.cell(I18n.percent(said, 1), "night.poll", _key(b, str(i)), said, "percent", {"facts": asked}, whose), PageCards.cell(I18n.percent(real, 1), "night.result", _key(b, str(i)), real, "percent", {"facts": [PageCards.fact("seats_won", float(b.parties[i].seats), "number")]}, whose), PageCards.cell(Kit.signed(real - said), "night.gap", _key(b, str(i)), real - said, "signed", {"facts": [PageCards.fact("poll", said, "percent", PageCards.topic("night.poll", _key(b, str(i)))), PageCards.fact("result", real, "percent", PageCards.topic("night.result", _key(b, str(i))))]}, whose)], "by": [b.short(i), said, real, real - said]})
	p.add(Ledger.of([{"name": _t("table.party")}, {"name": _t("table.poll"), "wide": 74.0, "figure": true, "topic": PageCards.head("night.poll")}, {"name": _t("table.result"), "wide": 74.0, "figure": true, "topic": PageCards.head("night.result")}, {"name": _t("table.gap"), "wide": 74.0, "figure": true, "topic": PageCards.head("night.gap")}], rows, 2))
	if n > 0:
		p.add(PageCards.give(Kit.para(_t("exit.off", {"n": I18n.num(off / n * 100.0, 2)}), 13, Look.TEXT_DIM), "night.off", _key(b, "all"), off / n, "percent", {"good": -1, "facts": asked + [PageCards.fact("parties", float(n), "number")]}))

static func _moments(p: PanelBase, b: NightBook) -> void:
	if b.g.moments.is_empty():
		return
	p.section(_t("moments"))
	for m: Dictionary in b.g.moments:
		var part := b.counted(b.place_of(float(m.hour)))
		p.add(PageCards.give(Kit.row([Kit.fixed(Kit.text(NightBook.clock(float(m.hour)), 15, Look.TEXT, Look.ui_bold), 104), Kit.wide(Kit.para(b.claim(m), 15)), Kit.text(_t("counted", {"n": I18n.percent(part, 0)}), 13, Look.TEXT_DIM)], 10), "night.counted", _key(b, "%d" % roundi(float(m.hour) * 60.0)), null, "", {"value": {"text": NightBook.clock(float(m.hour))}, "facts": [PageCards.fact("counted", part, "percent0")]}))

static func _regions(p: PanelBase, b: NightBook) -> void:
	p.section(_t("regions"))
	var top: Array = b.order.slice(0, 4)
	var heads: Array = [{"name": Kit.t("ui.region")}, {"name": _t("table.half"), "wide": 84.0, "figure": true, "topic": PageCards.head("night.half")}]
	for i: int in top:
		heads.append({"name": b.short(i), "wide": 58.0, "figure": true, "topic": str(b.parties[i].party.ref)})
	var rows: Array = []
	for r in b.regions.size():
		var x := b.region(b.last(), r)
		var half := _half(b, r)
		var cells: Array = [Kit.para(str(b.regions[r].name), 15), PageCards.cell(NightBook.clock(half), "night.half", _key(b, "r%d" % r), null, "", {"value": {"text": NightBook.clock(half)}}, {"who": str(b.regions[r].name)})]
		var by: Array = [str(b.regions[r].name), half]
		for i: int in top:
			cells.append(PageCards.cell(I18n.num(float(x.votes[i]) * 100.0, 1), "night.region", _key(b, "r%d.%d" % [r, i]), x.votes[i], "percent", {"facts": [PageCards.fact("whole", float(b.parties[i].votes), "percent", PageCards.topic("night.result", _key(b, str(i))))]}, {"who": "%s, %s" % [b.parties[i].party.name, b.regions[r].name]}, b.tone(i)))
			by.append(float(x.votes[i]))
		rows.append({"cells": cells, "by": by})
	p.add(Ledger.of(heads, rows, 2))

static func _half(b: NightBook, r: int) -> float:
	for i in b.frames.size():
		if float(b.region(float(i), r).counted) >= 0.5:
			return float(b.frames[i].hour)
	return float(b.frames.back().hour)

static func _places(p: PanelBase, b: NightBook) -> void:
	p.section(_t("places"))
	p.add(Poster.note(_t("places.about")))
	var top: Array = b.order.slice(0, 5)
	for kind: String in ["village", "town", "city"]:
		var sums: Array = b.parties.map(func(_x: Dictionary) -> float: return 0.0)
		var all := 0.0
		for x: Dictionary in b.places:
			if x.kind == kind:
				for j in sums.size():
					sums[j] += float(x.votes[j])
					all += float(x.votes[j])
		if all <= 0.0:
			continue
		var parts: Array = top.map(func(i: int) -> Array: return [sums[i] / all, b.tone(i)])
		var shares: Array = top.map(func(i: int) -> Dictionary: return {"name": b.parties[i].party.name, "value": sums[i], "topic": str(b.parties[i].party.ref)})
		p.add(PageCards.give(Poster.line(_t("place." + kind), ScaleBar.of(parts, 1.0, [], 18.0), Poster.short(all)), "night.place", _key(b, kind), all, "people", {"parts": PageCards.parts(shares, all)}, {"who": _t("place." + kind)}))
	p.add(Kit.flow(top.map(func(i: int) -> Control: return Kit.row([AssemblyPage.block(b.parties[i].party, 12.0), Cards.attach(Kit.text(b.short(i), 14, Look.TEXT_DIM), str(b.parties[i].party.ref))], 6)), 14))

static func of_state(p: PanelBase, country: int) -> void:
	var g: Variant = await p.get_data("politics.elections", {"country": country})
	if g != null:
		past(p, country, g.past)
