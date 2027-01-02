class_name ForeignPage
extends RefCounted

const SHOWN := 6

static func _who(c: int, size := 15) -> Control:
	var one := Panels.country(c, size)
	one.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var link := one.get_child(one.get_child_count() - 1)
	if link is Button:
		link.clip_text = true
		link.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		link.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return one

static func whole(c: int, size := 15) -> Control:
	var one := _who(c, size)
	var link := one.get_child(one.get_child_count() - 1)
	if link is Button:
		link.clip_text = false
		link.text_overrun_behavior = TextServer.OVERRUN_NO_TRIMMING
		link.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return one

static func names(list: Array, size := 14) -> Control:
	var f := Kit.flow([], 14)
	for c in list:
		var one := Panels.country(int(c), size)
		one.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		f.add_child(one)
	return f

static func relations(p: PanelBase) -> void:
	var list: Variant = await p.get_data("nations.relations")
	if list == null:
		return
	var ink := Book.ink("world")
	var count := func(f: Callable) -> int: return list.filter(f).size()
	p.add(Cards.attach(Poster.facts([
		Poster.fact(str(count.call(func(x: Dictionary) -> bool: return x.allied)), Kit.t("shell.world.allies")),
		Poster.fact(str(count.call(func(x: Dictionary) -> bool: return x.war)), Kit.t("shell.world.wars")),
		Poster.fact(str(count.call(func(x: Dictionary) -> bool: return x.sanctions[0] or x.sanctions[1])), Kit.t("shell.world.sanctions")),
		Poster.fact(str(count.call(func(x: Dictionary) -> bool: return x.broken)), Kit.t("shell.world.broken")),
	], 4), "special_ties"))
	p.add(Poster.actions([Kit.on_map(Kit.t("ui.on_map"), "relations")]))
	p.offer([Panels.act("nations.treaty"), Panels.act("nations.contract"), Panels.act("nations.demand"), Panels.act("nations.sanction"), Panels.act("nations.aid"), Panels.act("nations.diplomatic_ties"), Panels.act("nations.list_person"), Panels.act("nations.indict"), Panels.act("nations.talks"), Panels.act("nations.pledge")])
	var weight := func(x: Dictionary) -> float: return x.trade * 3 + absf(x.score) / 130.0 + (float(x.threat) if x.threat != null else 0.0) + (3.0 if x.war else 0.0) + log(maxf(Game.defs.countries[int(x.country)].gdp, 1.0)) * 0.05
	var rows: Array = []
	for x in list:
		var c := int(x.country)
		var score := float(x.score)
		rows.append({"cells": func() -> Array: return [_tied(x), Cards.attach(Pull.of(score, 100.0), "relation_with/%d" % c), MarketPage.figure(Kit.signed(score, false), "relation_with/%d" % c), MarketPage.figure(I18n.percent(x.trade), "trade_share/%d" % c), MarketPage.figure(I18n.percent(x.threat, 0), "threat_from/%d" % c, "", Look.RED if x.threat > 0.3 else Look.TEXT) if x.threat != null else MarketPage.none()],
			"by": [Game.country_name(c), score, score, float(x.trade), float(x.threat) if x.threat != null else -1.0, weight.call(x)], "mine": str(p.args.get("item", "")) == "country:%d" % c, "wrap": func(line: Control) -> Control: return p.pick(line, "country:%d" % c, Game.country_name(c), _toward(c))})
	p.add(Ledger.of([{"name": Kit.t("ui.country")}, {"name": Kit.t("ui.relation"), "wide": 130.0, "topic": "relation"}, {"name": "", "wide": 44.0, "figure": true, "sorts": false}, {"name": Kit.t("ui.trade_share"), "wide": 62.0, "figure": true, "topic": "trade_share"}, {"name": Kit.t("ui.threat"), "wide": 78.0, "figure": true, "topic": "threat_from"}], rows, 5))
	p.add(Poster.note(Kit.t("shell.world.relations")))
	await marks(p)

static func _toward(c: int) -> Array:
	if not Game.can_act():
		return []
	return [Cards.skip(Kit.button(Kit.t("shell.world.open"), func() -> void: Game.open_panel.emit("country", {"country": c})))] + ["treaty", "contract", "aid", "talks", "diplomatic_ties", "demand", "sanction"].map(func(a: String) -> Variant: return Deed.toward("nations." + a, "country", c))

static func _tied(x: Dictionary) -> Control:
	var name := Kit.row([_who(int(x.country))], 6)
	for k: Array in [["war", x.war, Look.RED], ["allied", x.allied, Look.GREEN], ["broken", x.broken, Look.RED], ["sanctions", x.sanctions[0] or x.sanctions[1], Look.RED]]:
		if k[1]:
			name.add_child(Kit.term(Kit.t("ui." + k[0]), "special_ties", 12, k[2]))
	return name

static func marks(p: PanelBase) -> void:
	var got: Variant = await p.get_data("nations.answers")
	if got == null or got.marks.is_empty() and got.silences.is_empty():
		return
	p.add(Cards.skip(Kit.para(Kit.t("shell.world.marks"), 18, Look.TEXT, Look.ui_bold)))
	for m in got.marks:
		p.add(Kit.row([_who(int(m.by)), Cards.skip(Kit.text(Kit.t("shell.world.mark." + str(m.kind)), 15, Look.TEXT_DIM)), Kit.wide(Kit.entity(str(m.who), str(m.name), 15)), Cards.skip(Kit.text(I18n.date(int(m.since)), 13, Look.TEXT_DIM))], 10))
	for x in got.silences:
		p.add(Kit.row([_who(int(x.by)), Cards.skip(Kit.text(Kit.t("shell.world.silence"), 15, Look.TEXT_DIM)), _who(int(x.on)), Cards.skip(Kit.text(I18n.date(int(x.since)), 13, Look.TEXT_DIM))], 10))

static func offers(p: PanelBase) -> void:
	var list: Variant = await p.get_data("nations.offers")
	var threats: Variant = await p.get_data("nations.threats")
	if list == null or threats == null:
		return
	if list.is_empty() and threats.is_empty():
		p.add(Poster.note(Kit.t("ui.no_offers")))
	for t in threats:
		var c := Kit.col(9)
		c.add_child(_between(int(t.from), int(t.to), I18n.date(int(t.deadline))))
		c.add_child(Cards.attach(Kit.para(Kit.t("ui.ultimatum", {"demand": t.demand, "means": t.means}), 18, Look.RED if t.nuclear else Look.TEXT, Look.ui_bold), "ultimatum"))
		if t.text != null:
			c.add_child(Cards.skip(Kit.para("„" + str(t.text) + "”", 15, Look.TEXT_DIM)))
		var id := int(t.id)
		var acts: Array = []
		if int(t.to) == Game.me() and Game.can_act():
			acts = [Panels.act("nations.answer", {"threat": id, "accept": true}, Kit.t("ui.yield")), Panels.act("nations.answer", {"threat": id, "accept": false}, Kit.t("ui.refuse"))]
		if int(t.from) == Game.me() and Game.can_act():
			acts = [Panels.act("nations.follow_through", {"threat": id, "act": true}, Kit.t("ui.act_on_it")), Panels.act("nations.follow_through", {"threat": id, "act": false}, Kit.t("ui.back_down"))]
		p.add(p.pick(Kit.card(c), "threat:%d" % id, Kit.t("ui.ultimatum", {"demand": t.demand, "means": t.means}), acts))
	for o in list:
		var c := Kit.col(9)
		var mine: bool = int(o.from) == Game.me()
		c.add_child(_between(int(o.from), int(o.to), I18n.date(int(o.until))))
		c.add_child(Cards.attach(Kit.para(p._what(o.what), 18, Look.TEXT, Look.ui_bold), "offer"))
		p.add(p.pick(Kit.card(c), "offer:%d" % int(o.id), "%s: %s" % [Game.country_name(int(o.from)), p._what(o.what)], [Panels.act("nations.reply", {"offer": int(o.id), "accept": true}, Kit.t("ui.accept")), Panels.act("nations.reply", {"offer": int(o.id), "accept": false}, Kit.t("ui.refuse"))] if not mine and Game.can_act() else []))

static func _between(a: int, b: int, until: String) -> Control:
	return Kit.row([_who(a), Sign.of("onward", 13, Look.TEXT_DIM), _who(b), Cards.skip(Kit.text(Kit.t("shell.world.until", {"date": until}), 14, Look.TEXT_DIM))], 10)

static func members(list: Array) -> Control:
	var box := Kit.col(0)
	box.add_child(names(list if list.size() <= SHOWN + 1 else list.slice(0, SHOWN)))
	if list.size() > SHOWN + 1:
		var more := Cards.skip(Kit.link(Kit.t("shell.world.more", {"n": list.size() - SHOWN}), func() -> void:
			Kit.clear(box)
			box.add_child(names(list)), 14))
		box.get_child(0).add_child(more)
	return box

static func treaties(p: PanelBase) -> void:
	var list: Variant = await p.get_data("nations.treaties")
	if list == null:
		return
	p.add(Cards.skip(Poster.lead(str(list.size()), I18n.count("shell.world.treaties", list.size()))))
	var trade: Array = list.filter(func(t: Dictionary) -> bool: return t.kind in ["free_trade", "customs_union"])
	list = list.filter(func(t: Dictionary) -> bool: return not trade.has(t))
	if not trade.is_empty():
		p.add(Kit.row([Kit.wide(Kit.term(I18n.count("ui.deals.count", trade.size(), {"n": trade.size()}), "free_trade", 17, Look.TEXT, Look.ui_bold)), Cards.skip(Kit.button(Kit.t("tab.deals"), func() -> void: Game.open_panel.emit("foreign", {"tab": "deals"})))], 10))
		p.add(Kit.line())
	var often := {}
	for t in list:
		for m in t.members:
			often[int(m)] = int(often.get(int(m), 0)) + 1
	for t in list:
		var others: Array = t.members.filter(func(m: float) -> bool: return int(m) != Game.me())
		others.sort_custom(func(a: float, b: float) -> bool: return a < b if often[int(a)] == often[int(b)] else often[int(a)] < often[int(b)])
		var c := Kit.col(6)
		var when: String = I18n.date(int(t.since)) + (" – " + I18n.date(int(t.until)) if t.until != null else "")
		var head := Kit.row([Kit.wide(Kit.term(t.text, "treaty." + str(t.kind), 17, Look.TEXT, Look.ui_bold))], 10)
		if t.secret:
			head.add_child(Kit.term(Kit.t("ui.secret"), "treaty." + str(t.kind), 13, Look.RED))
		head.add_child(Cards.skip(Kit.text(when, 13, Look.TEXT_DIM)))
		c.add_child(head)
		if t.get("pays") == null or others != [t.pays.from]:
			c.add_child(members(others))
		if t.get("pays") != null:
			c.add_child(Kit.row([_who(int(t.pays.from)), Kit.term(Kit.t("shell.world.pays", {"musd": I18n.money(float(t.pays.musd), "USD")}), "treaty.aid", 15, Look.TEXT)], 10))
		p.add(p.pick(c, "treaty:%s/%d" % [t.kind, int(others[0]) if not others.is_empty() else -1], "%s: %s" % [I18n.t("treaty." + str(t.kind)), Game.country_name(int(others[0]))] if not others.is_empty() else "", [Panels.act("nations.end_treaty", {"country": int(others[0]), "kind": t.kind})] if others.size() == 1 and Game.can_act() else []))

static func blocs(p: PanelBase) -> void:
	var list: Variant = await p.get_data("nations.accession")
	if list == null:
		return
	var order: Array = list.filter(func(b: Dictionary) -> bool: return b.member) + list.filter(func(b: Dictionary) -> bool: return not b.member)
	if Game.can_act():
		p.offer([Panels.act("nations.found_bloc")])
	for b in order:
		var c := Kit.col(8)
		var step := "leave" if b.member else "apply"
		var head := Kit.row([Kit.wide(Kit.term(b.bloc if b.founded else I18n.t("choice.bloc." + b.bloc), "bloc_founded" if b.founded else "bloc." + str(b.bloc), 19, Look.TEXT, Look.ui_bold))], 10)
		if b.member:
			head.add_child(Kit.term(Kit.t("ui.member"), "bloc_membership", 14, Look.GREEN))
		var acts: Array = [Panels.act("nations.bloc", {"bloc": b.bloc, "step": step}, Kit.t("ui.bloc." + step))] if Game.can_act() else []
		c.add_child(head)
		if b.progress != null:
			c.add_child(Poster.share(Kit.t("ui.accession"), b.progress, Book.ink("world"), "bloc_membership"))
		if b.founded:
			c.add_child(members(b.members))
		if b.member and b.bloc in ["EU", "EAEU"]:
			for s in b.blocked:
				c.add_child(Kit.told([Kit.wide(Kit.text(s.name, 15)), Kit.text(Kit.t("ui.bloc.against", {"n": I18n.percent(s.against, 0)}), 14, Look.RED if s.against > 0.35 else Look.TEXT_DIM)], "bloc_matter"))
			for s in b.stances:
				c.add_child(Cards.attach(Kit.para(Kit.t("ui.bloc.we_support" if s.support else "ui.bloc.we_reject", {"topic": s.name}), 14, Look.TEXT_DIM), "bloc_matter"))
			if Game.can_act():
				acts.append(Panels.act("nations.bloc_stance", {"bloc": b.bloc}))
		if not b.member and not b.founded:
			for t in b.terms:
				var line := Poster.reason(Poster.capital(str(t.text)), float(t.value))
				if line != null:
					c.add_child(Cards.attach(line, "bloc_term.%s" % str(t.get("key", "")).trim_prefix("why.")))
		p.add(p.pick(Kit.card(c), "bloc:%s" % b.bloc, b.bloc if b.founded else I18n.t("choice.bloc." + b.bloc), acts))
