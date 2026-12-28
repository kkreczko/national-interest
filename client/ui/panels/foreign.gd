extends PanelBase

const Orgs := preload("res://ui/panels/orgs.gd")
const Crossings := preload("res://ui/panels/crossings.gd")
const Land := preload("res://ui/panels/land.gd")

func title() -> String:
	return Kit.t("panel.foreign")

func tabs() -> Array:
	return ["relations", "offers", "treaties", "blocs", "borders", "crossings", "orgs"]

func fill(t: String) -> void:
	match t:
		"relations": await _relations()
		"offers": await _offers()
		"treaties": await _treaties()
		"blocs": await _blocs()
		"borders": await Land.world(self)
		"crossings": await Crossings.fill(self)
		"orgs": await Orgs.fill(self)

func _relations() -> void:
	var list: Variant = await get_data("nations.relations")
	if list == null:
		return
	add(Kit.flow([Panels.act("nations.treaty"), Panels.act("nations.contract"), Panels.act("nations.demand"), Panels.act("nations.sanction"), Panels.act("nations.aid"), Panels.act("nations.diplomatic_ties"), Panels.act("nations.pledge"), Kit.on_map(Kit.t("ui.on_map"), "relations")], 6))
	var weight := func(x: Dictionary) -> float: return x.trade * 3 + absf(x.score) / 130.0 + (float(x.threat) if x.threat != null else 0.0) + (3.0 if x.war else 0.0) + log(maxf(Game.defs.countries[int(x.country)].gdp, 1.0)) * 0.05
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return weight.call(a) > weight.call(b))
	var rows: Array = []
	for x in list.slice(0, 90):
		var tags: Array[String] = []
		for k in ["war", "allied", "broken"]:
			if x[k]:
				tags.append(Kit.t("ui." + k))
		if x.sanctions[0] or x.sanctions[1]:
			tags.append(Kit.t("ui.sanctions"))
		rows.append([Panels.country(int(x.country)), Kit.term(", ".join(tags), "special_ties", 13, Look.RED if x.war else Look.TEXT_DIM), Kit.number(Kit.signed(x.score, false), Look.score(x.score / 60.0)), I18n.percent(x.trade), I18n.percent(x.threat, 0) if x.threat != null else "–"])
	add(Kit.table([Kit.t("ui.country"), "", Kit.t("ui.relation"), Kit.t("ui.trade_share"), Kit.t("ui.threat")], rows, [], ["", "special_ties", "relation_with/{}", "trade_share/{}", "threat_from/{}"], list.slice(0, 90).map(func(x: Dictionary) -> String: return str(int(x.country)))))

func _offers() -> void:
	var offers: Variant = await get_data("nations.offers")
	var threats: Variant = await get_data("nations.threats")
	if offers == null or threats == null:
		return
	if offers.is_empty() and threats.is_empty():
		add(Kit.dim(Kit.t("ui.no_offers"), 15))
	for t in threats:
		var c := Kit.col(6)
		c.add_child(Kit.row([Panels.country(int(t.from)), Kit.text("→", 16, Look.TEXT_DIM), Panels.country(int(t.to)), Kit.text(I18n.date(int(t.deadline)), 14, Look.AMBER)]))
		c.add_child(Cards.attach(Kit.para(Kit.t("ui.ultimatum", {"demand": t.demand, "means": t.means}), 16, Look.RED if t.nuclear else Look.TEXT), "ultimatum"))
		if t.text != null:
			c.add_child(Cards.skip(Kit.para("„" + str(t.text) + "”", 15, Look.TEXT_DIM, Look.serif_italic)))
		if int(t.to) == Game.me() and Game.can_act():
			c.add_child(Kit.flow([Panels.act("nations.answer", {"threat": int(t.id), "accept": true}, Kit.t("ui.yield")), Panels.act("nations.answer", {"threat": int(t.id), "accept": false}, Kit.t("ui.refuse"))], 6))
		if int(t.from) == Game.me() and Game.can_act():
			c.add_child(Kit.flow([Panels.act("nations.follow_through", {"threat": int(t.id), "act": true}, Kit.t("ui.act_on_it")), Panels.act("nations.follow_through", {"threat": int(t.id), "act": false}, Kit.t("ui.back_down"))], 6))
		add(Kit.card(c))
	for o in offers:
		var c := Kit.col(6)
		var mine: bool = int(o.from) == Game.me()
		c.add_child(Kit.row([Panels.country(int(o.to if mine else o.from)), Kit.term(Kit.t("ui.our_offer") if mine else Kit.t("ui.their_offer"), "offer", 14, Look.TEXT_DIM), Kit.text(I18n.date(int(o.until)), 14, Look.AMBER)]))
		c.add_child(Cards.attach(Kit.para(_what(o.what), 16), "offer"))
		if not mine and Game.can_act():
			c.add_child(Kit.flow([Panels.act("nations.reply", {"offer": int(o.id), "accept": true}, Kit.t("ui.accept")), Panels.act("nations.reply", {"offer": int(o.id), "accept": false}, Kit.t("ui.refuse"))], 6))
		add(Kit.card(c))

func _what(w: Dictionary) -> String:
	match str(w.kind):
		"treaty": return I18n.t("treaty." + str(w.treaty).to_snake_case()) + (" · " + Kit.t("ui.secret") if w.secret else "")
		"contract": return Kit.t("ui.contract." + ("sell" if w.sell else "buy"), {"good": I18n.pick(Game.defs.goods[int(w.good)].name), "weekly": I18n.num(w.weekly, 1), "months": int(w.months), "price": I18n.percent(w.price, 0)})
		"peace": return I18n.t("peace." + str(w.terms))
		"land":
			var list := func(a: Array) -> String: return ", ".join(a.map(func(r: Variant) -> String: return Game.region_name(int(r))))
			var key := "land_swap" if not w.swap.is_empty() else "land_ask" if w.ask else "land"
			return Kit.t("offerkind." + key, {"regions": list.call(w.regions), "swap": list.call(w.swap)}) + (". " + Kit.t("offerkind.price", {"price": I18n.money(w.price, "USD")}) if w.price > 0.0 else "")
		"union": return Kit.t("offerkind.union", {"into": Game.country_name(int(w.into))})
	return Kit.t("offerkind." + str(w.kind))

func _treaties() -> void:
	var list: Variant = await get_data("nations.treaties")
	if list == null:
		return
	for t in list:
		var c := Kit.col(4)
		c.add_child(Kit.row([Kit.wide(Kit.term(t.text + (" · " + Kit.t("ui.secret") if t.secret else ""), "treaty." + str(t.kind), 16)), Kit.text(I18n.date(int(t.since)) + (" – " + I18n.date(int(t.until)) if t.until != null else ""), 13, Look.TEXT_DIM)]))
		var others: Array = t.members.filter(func(m: float) -> bool: return int(m) != Game.me())
		var f := Kit.flow([], 10)
		for m in others.slice(0, 30):
			f.add_child(Panels.country(int(m), 14))
		c.add_child(f)
		if others.size() == 1 and Game.can_act():
			c.add_child(Kit.row([Panels.act("nations.end_treaty", {"country": int(others[0]), "kind": t.kind})]))
		add(Kit.card(c))

func _blocs() -> void:
	var list: Variant = await get_data("nations.accession")
	if list == null:
		return
	if Game.can_act():
		add(Kit.flow([Panels.act("nations.found_bloc")], 6))
	for b in list:
		var c := Kit.col(5)
		var step := "leave" if b.member else "apply"
		c.add_child(Kit.row([Kit.wide(Kit.term(b.bloc if b.founded else I18n.t("choice.bloc." + b.bloc), "bloc_founded" if b.founded else "bloc." + str(b.bloc), 18, Look.TEXT, Look.ui_bold)), Kit.term(Kit.t("ui.member"), "bloc_membership", 14, Look.GREEN) if b.member else Kit.fill(), Panels.act("nations.bloc", {"bloc": b.bloc, "step": step}, Kit.t("ui.bloc." + step))]))
		if b.progress != null:
			c.add_child(Kit.meter(Kit.t("ui.accession"), b.progress, Look.AMBER, "", "bloc_membership"))
		if b.founded:
			var f := Kit.flow([], 10)
			for m in b.members:
				f.add_child(Panels.country(int(m), 14))
			c.add_child(f)
		if b.member and b.bloc in ["EU", "EAEU"]:
			for s in b.blocked:
				c.add_child(Kit.told([Kit.wide(Kit.text(s.name, 14)), Kit.text(Kit.t("ui.bloc.against", {"n": I18n.percent(s.against, 0)}), 13, Look.RED if s.against > 0.35 else Look.TEXT_DIM)], "bloc_matter"))
			for s in b.stances:
				c.add_child(Cards.attach(Kit.dim(Kit.t("ui.bloc.we_support" if s.support else "ui.bloc.we_reject", {"topic": s.name}), 14), "bloc_matter"))
			c.add_child(Kit.flow([Panels.act("nations.bloc_stance", {"bloc": b.bloc})], 6))
		if not b.member and not b.founded:
			c.add_child(Kit.reasons(b.terms, 1.0, "bloc_term.{}"))
		add(Kit.card(c))
