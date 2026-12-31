class_name PursePage
extends RefCounted

const GROUPS := ["safety", "power", "dynasty", "show", "style"]

static func ink() -> Color:
	return Book.ink("record")

static func _open(p: PanelBase) -> Variant:
	var x: Variant = await p.get_data("people.purse")
	if x == null:
		return null
	if not x.ready:
		p.add(Poster.note(Kit.t("ui.interest.closed")))
		return null
	return x

static func _fact(value: String, key: String, topic: String) -> Control:
	return Poster.fact(value, Poster.capital(Kit.t("ui.interest." + key)), topic)

static func _told(topic: String, s: String, tone := Look.TEXT_DIM, size := 14) -> Control:
	return Cards.attach(Kit.para(s, size, tone), topic)

static func _colon(key: String) -> String:
	return Poster.capital(Kit.t("ui.interest." + key)).trim_suffix(":") + ": "

static func fortune(p: PanelBase) -> void:
	var x: Variant = await _open(p)
	if x == null:
		return
	Office.skin = str(x.skin)
	if Office.has(Office.skin) and not Posts.leader().is_empty():
		p.add(Office.band(Posts.leader(), Office.skin))
	p.add(Cards.attach(Poster.lead(I18n.local(x.total), Kit.t("shell.purse.lead")), "purse"))
	p.add(Poster.note(Kit.t("ui.interest.about")))
	p.add(Poster.facts([_fact(I18n.local(x.free), "purse_free", "purse_free"), _fact(I18n.local(x.hidden), "purse_hidden", "purse_hidden")], 2))
	if not x.trophies.is_empty():
		p.section(Kit.t("ui.interest.trophies"))
		p.add(Kit.flow(x.trophies.map(func(t: Dictionary) -> Control: return Cards.skip(Kit.text(str(t.name), 16, Look.TEXT, Look.ui_bold))), 20))
	p.section(Kit.t("ui.interest.assets"), "purse")
	p.add(Poster.note(Kit.t("shell.purse.trace")))
	p.add(Ledger.of([{"name": Kit.t("ui.interest.kind")}, {"name": Kit.t("ui.interest.place"), "wide": 100.0}, {"name": Kit.t("ui.interest.status"), "wide": 100.0, "topic": "asset_declaration"}, {"name": Kit.t("shell.purse.traced"), "wide": 110.0, "topic": "asset_trace"}, {"name": Kit.t("ui.interest.value"), "wide": 104.0, "figure": true, "topic": "asset_value"}], x.assets.map(func(a: Dictionary) -> Dictionary:
		var state: String = "frozen" if a.frozen != null else "declared" if a.declared else "hidden"
		return {"cells": [Kit.term(Poster.capital(str(a.name)), "holding." + str(a.kind), 15), Kit.entity(a.place.id, a.place.name, 15), Kit.term(Poster.capital(Kit.t("ui.interest." + state)), "asset_declaration", 15, Look.TEXT_DIM if state == "declared" else Look.RED), Cards.attach(ScaleBar.of([[float(a.trace), Look.TEXT_DIM if a.declared else Look.fill(Look.RED)]], 1.0, [], 12.0), "asset_trace"), Cards.attach(MarketPage.figure(I18n.local(a.value), ""), "asset_value")], "by": [str(a.name), str(a.place.name), state, float(a.trace), float(a.value)]}), 4))
	if not x.shares.is_empty():
		p.section(Kit.t("ui.interest.shares"), "holding.shares")
	for s in x.shares:
		p.add(Kit.row([Kit.wide(Kit.entity(s.firm.id, s.firm.name)), Kit.number(I18n.percent(s.share, 2), Look.TEXT_DIM, 15, "holding.shares"), Kit.number(I18n.local(s.value), Look.TEXT, 16, "holding.shares"), Panels.act("people.trade_shares", {"firm": s.firm.id, "sell": true}, Kit.t("ui.interest.sell"))], 12))
	p.section(Kit.t("ui.interest.flow"))
	if x.flow.is_empty():
		p.add(Poster.note(Kit.t("ui.first_month.note")))
	var most: float = x.flow.reduce(func(n: float, f: Dictionary) -> float: return maxf(n, absf(f.value)), 1e-9)
	for f in x.flow:
		p.add(Poster.line(Poster.capital(str(f.name)), Pull.of(float(f.value), most), ("+" if f.value > 0 else "") + I18n.local(f.value), "purse_flow." + str(f.id), Look.TEXT, 134.0))
	if not x.debts.is_empty():
		p.section(Kit.t("ui.interest.debts"))
		p.add(Poster.note(Kit.t("ui.interest.debts.about")))
	for d in x.debts:
		p.add(Panels.person_row(d.who, Kit.number(I18n.local(d.amount), Look.RED, 16, "private_deal")))
	var waiting: Variant = await p.get_data("market.orders")
	var mine: Array = [] if waiting == null else waiting.orders.filter(func(o: Dictionary) -> bool: return str(o.who).begins_with("person:"))
	if not mine.is_empty():
		p.section(Kit.t("ui.exchange.private_orders"), "stock.order")
	for o in mine:
		var firm := str(o.firm)
		p.add(Kit.row([Kit.wide(Cards.attach(Kit.link(str(o.name), func() -> void: Game.open_panel.emit("exchange", {"tab": "companies", "firm": firm})), firm)), Kit.term(Kit.t("ui.exchange.buys" if o.buy else "ui.exchange.sells"), "stock.order", 14, Look.GREEN if o.buy else Look.RED), Kit.number("%s / %s" % [I18n.percent(o.done, 2), I18n.percent(o.share, 2)], Look.TEXT_DIM, 15, "stock.order"), Panels.act("market.cancel", {"order": int(o.id)}, Kit.t("ui.exchange.cancel"))], 12))
	p.section(Kit.t("ui.interest.move"))
	p.add(Poster.actions([Panels.act("people.stash"), Panels.act("people.trade_shares"), Panels.act("people.donate"), Cards.skip(Kit.button(Kit.t("ui.sway.gift"), func() -> void: Game.open_panel.emit("law", {"tab": "sway"})))]))
	p.section(Kit.t("ui.interest.take"))
	p.add(Kit.row([Kit.wide(Kit.term(Poster.capital(Kit.t("ui.interest.kickback")), "action.people.kickbacks", 15)), Kit.number(I18n.percent(x.kickback, 0), Look.RED if x.kickback > 0 else Look.TEXT, 16, "action.people.kickbacks"), Panels.act("people.kickbacks", {}, Kit.t("ui.interest.set"))], 12))
	for f in x.state_firms.slice(0, 5):
		p.add(Kit.row([Kit.wide(Kit.entity(f.id, f.name)), Kit.number(Kit.t("ui.interest.limit", {"sum": I18n.local(f.limit)}), Look.TEXT_DIM, 14, "action.people.skim"), Panels.act("people.skim", {"firm": f.id}, Kit.t("ui.interest.skim"))], 12))

static func offers(p: PanelBase) -> void:
	var x: Variant = await _open(p)
	if x == null:
		return
	p.section(Kit.t("ui.interest.offers"), "private_offer")
	if x.offers.is_empty():
		p.add(Poster.note(Kit.t("ui.interest.offers.none")))
	for o in x.offers:
		p.add(_offer(o))
	p.section(Kit.t("ui.interest.pay"), "action.people.pay")
	p.add(Poster.note(Kit.t("ui.interest.pay.about")))
	var pick := OptionButton.new()
	for q: String in p.PURPOSES:
		pick.add_item(Poster.capital(Kit.t("choice.pay.purpose." + q)))
	pick.select(p.PURPOSES.find(p._purpose))
	pick.item_selected.connect(func(i: int) -> void:
		p._purpose = p.PURPOSES[i]
		p.reload())
	p.add(Kit.flow([Cards.attach(pick, "action.people.pay")]))
	var list: Variant = await p.get_data("people.bribable", {"purpose": p._purpose})
	if list == null:
		return
	if list.is_empty():
		p.add(Poster.note(Kit.t("ui.interest.pay.none")))
	for q in list.slice(0, 25):
		if not p._purpose in ["vote", "verdict"]:
			var b := Panels.act("people.pay", {"person": q.id, "purpose": p._purpose}, Kit.t("ui.interest.pay.do"))
			b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
			p.add(Panels.person_row(q, b))
			continue
		p.add(Panels.person_row(q))
		for m in q.matters:
			p.add(Kit.row([Kit.wide(Cards.skip(Kit.para(str(m.title), 14, Look.TEXT_DIM))), Panels.act("people.pay", {"person": q.id, "purpose": p._purpose, "matter": m.id, "against": false}, Kit.t("ui.interest.for")), Panels.act("people.pay", {"person": q.id, "purpose": p._purpose, "matter": m.id, "against": true}, Kit.t("ui.interest.against"))], 8))

static func _offer(o: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Panels.person_row(o.by, Kit.number(I18n.local(o.amount), Look.GREEN, 18, "private_offer") if o.amount > 0 else null))
	c.add_child(Cards.skip(Kit.para("„" + I18n.amounts(str(o.text)) + "”", 17)))
	c.add_child(_told("private_offer", Poster.capital(str(o.name)) + (": " + str(o.matter) if str(o.matter) != "" else "")))
	c.add_child(_told("private_offer", _colon("from") + str(o.from.name)))
	c.add_child(_told("private_offer", _colon("until") + I18n.date(int(o.until))))
	var tools: Array = [Panels.act("people.take_offer", {"offer": int(o.id)}, Kit.t("ui.interest.accept")), Panels.act("people.refuse_offer", {"offer": int(o.id), "report": false}, Kit.t("ui.interest.refuse"))]
	if o.what != "obey":
		tools.append(Panels.act("people.refuse_offer", {"offer": int(o.id), "report": true}, Kit.t("ui.interest.report")))
	tools.append(Cards.attach(Kit.button(Kit.t("ui.talk"), func() -> void: Game.open_panel.emit("talk", {"person": o.by.id})), "private_offer"))
	c.add_child(Poster.actions(tools))
	c.add_child(Kit.line())
	return c

static func deals(p: PanelBase) -> void:
	var x: Variant = await _open(p)
	if x == null:
		return
	p.add(Poster.note(Kit.t("ui.interest.deals.about")))
	if x.deals.is_empty():
		p.add(Kit.para(Kit.t("ui.interest.deals.none"), 16))
	for d in x.deals:
		p.add(_deal(d))

static func _deal(d: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.row([Kit.wide(Cards.attach(Kit.para(Poster.capital(str(d.name)) + (": " + str(d.matter) if str(d.matter) != "" else ""), 17, Look.TEXT, Look.ui_bold), "private_deal")), Kit.number(("−" if d.given else "+") + I18n.local(d.amount), Look.RED if d.given else Look.GREEN, 18, "private_deal")], 12))
	c.add_child(_told("private_deal", Poster.capital(str(d.state_name)) + ", " + Kit.t("ui.interest.since") + " " + I18n.date(int(d.since)) + (", " + Kit.t("ui.interest.due") + " " + I18n.date(int(d.due)) if d.state == "pending" else ""), Look.RED if d.state in ["broken", "out"] else Look.TEXT_DIM))
	c.add_child(Panels.person_row(d["with"]) if d["with"].has("position") else Kit.entity(d["with"].id, d["with"].name))
	if d.rest > 0:
		c.add_child(Kit.row([Kit.wide(Kit.term(Poster.capital(Kit.t("ui.interest.rest")), "private_deal", 14, Look.TEXT_DIM)), Kit.number(I18n.local(d.rest), Look.TEXT, 16, "private_deal")], 12))
	if d.leaker != null:
		c.add_child(Cards.skip(Kit.para(Kit.t("ui.interest.leaker", {"name": d.leaker.name}), 15, Look.RED, Look.ui_bold)))
	c.add_child(Kit.term(Poster.capital(Kit.t("ui.interest.knows")), "private_deal", 15, Look.TEXT, Look.ui_bold))
	if d.knows.is_empty():
		c.add_child(Poster.note(Kit.t("ui.interest.knows.none")))
	for k in d.knows:
		var who := Kit.col(-3)
		who.add_child(Kit.entity(k.id, k.name, 15))
		who.add_child(Cards.skip(Kit.text(Kit.t("ui.interest.dead") if k.dead else str(k.position), 13, Look.TEXT_DIM)))
		c.add_child(Kit.row([Kit.wide(who), Cards.attach(Poster.hold(Pull.of(float(k.feel), 1.0), 180), "opinion", k.id)], 12))
	if d.state == "pending" and not d.given:
		c.add_child(Poster.actions([Panels.act("people.renege", {"deal": int(d.id)})]))
	c.add_child(Kit.line())
	return c

static func exposure(p: PanelBase) -> void:
	var x: Variant = await _open(p)
	if x == null:
		return
	p.add(Cards.attach(Poster.lead(I18n.percent(x.exposure.value, 0), Kit.t("shell.purse.exposure")), "purse_risk"))
	if x.exposure.reasons.is_empty():
		p.add(Poster.note(Kit.t("ui.interest.why.none")))
	else:
		p.add(Poster.note(Kit.t("shell.purse.reasons")))
	var far := Pull.most(x.exposure.reasons.map(func(r: Dictionary) -> float: return float(r.value)))
	for r in x.exposure.reasons:
		p.add(Poster.line(Poster.capital(str(r.text)), Pull.of(float(r.value), far, -1), Kit.signed(float(r.value)), "purse_risk"))
	p.section(Kit.t("shell.purse.shield"))
	p.add(Poster.share(Poster.capital(Kit.t("ui.interest.purse_clean")), x.clean, ink(), "purse_clean"))
	p.add(Poster.share(Poster.capital(Kit.t("ui.interest.purse_escape")), x.fall.coup_escape, ink(), "purse_escape"))
	p.section(Kit.t("ui.interest.country"))
	p.add(Poster.share(Poster.capital(Kit.t("ui.interest.lawlessness")), x.corruption, Look.fill(Look.RED), "lawlessness"))
	p.add(Poster.share(Poster.capital(Kit.t("ui.interest.prosecution")), x.law, ink(), "prosecution"))
	p.section(Kit.t("ui.interest.declaration"), "asset_declaration")
	p.add(_told("asset_declaration", Kit.t("ui.interest.filed", {"date": I18n.date(int(x.filed))}) if x.filed != null else Kit.t("ui.interest.unfiled"), Look.TEXT, 15))
	p.add(Poster.actions([Panels.act("people.declaration", {"honest": true}, Kit.t("ui.interest.honest")), Panels.act("people.declaration", {"honest": false}, Kit.t("ui.interest.dishonest"))]))
	p.section(Kit.t("ui.interest.probes"))
	if x.probes.is_empty():
		p.add(Poster.note(Kit.t("ui.interest.probes.none")))
	for q in x.probes:
		var c := Kit.col(5)
		c.add_child(Panels.person_row(q.who, Kit.term(Poster.capital(str(q.stage_name)), "prosecution", 15, Look.RED if q.ours else Look.TEXT_DIM, Look.ui_bold)))
		c.add_child(_told("prosecution", "%s, %s %s" % [q.by, Kit.t("ui.interest.since"), I18n.date(int(q.since))]))
		if q.taken > 0:
			c.add_child(Kit.row([Kit.wide(Kit.term(Poster.capital(Kit.t("ui.interest.taken")), "prosecution", 14, Look.TEXT_DIM)), Kit.number(I18n.local(q.taken), Look.TEXT, 16, "prosecution")], 12))
		if q.stage in ["inquiry", "charged"]:
			c.add_child(Poster.actions([Panels.act("people.drop_probe", {"probe": int(q.id)})]))
		c.add_child(Kit.line())
		p.add(c)
	p.add(Poster.actions([Panels.act("people.probe")]))

static func purchases(p: PanelBase) -> void:
	var x: Variant = await _open(p)
	if x == null:
		return
	p.add(Cards.attach(Poster.lead(I18n.local(x.free), Kit.t("shell.purse.free")), "purse_free"))
	for g: String in GROUPS:
		var list: Array = x.goods.filter(func(q: Dictionary) -> bool: return q.group == g)
		if list.is_empty():
			continue
		p.section(Kit.t("ui.interest.group." + g))
		if g == "style":
			p.add(Poster.note(Kit.t("ui.interest.style.about")))
		list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.price < b.price)
		for q in list:
			p.add(_good(q, x))

static func _good(q: Dictionary, x: Dictionary) -> Control:
	var topic := "private_good." + str(q.id)
	var said := Kit.col(1)
	said.add_child(Kit.term(str(q.name), topic, 16, Look.TEXT, Look.ui_bold))
	said.add_child(Cards.skip(Kit.para(str(q.about), 14, Look.TEXT_DIM)))
	for o in q.owned:
		said.add_child(Cards.skip(Kit.para(Poster.capital(Kit.t("ui.interest.owned")) + (": " + str(o.target.name) if o.target != null else "") + (", " + Kit.t("ui.interest.known") if o.out else ""), 14, Look.RED if o.out else Look.GREEN)))
	if q.barred != null:
		said.add_child(Cards.skip(Kit.para(Poster.capital(I18n.error(str(q.barred))), 14, Look.TEXT, Look.ui_medium)))
	var cost := Kit.col(-2)
	var price := Kit.number(I18n.local(q.price) if q.price > 0 else Kit.t("ui.interest.free"), Look.TEXT if q.afford else Look.TEXT_DIM, 16, topic)
	price.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	cost.add_child(price)
	if q.upkeep > 0:
		var keep := Kit.number(Kit.t("shell.purse.upkeep", {"n": I18n.local(q.upkeep)}), Look.TEXT_DIM, 13, "private_upkeep")
		keep.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		cost.add_child(keep)
	var c := Kit.col(5)
	var r := Kit.row([Kit.wide(said), Poster.top(Kit.fixed(cost, 142))], 14)
	c.add_child(r)
	if q.barred == null and (q.owned.is_empty() or q.many):
		if q.target == "media":
			var pick := OptionButton.new()
			for m in x.outlets:
				pick.add_item(m.name)
			var buy := Kit.button(Kit.t("ui.interest.buy"), func() -> void:
				if pick.selected >= 0:
					Game.open_panel.emit("action", {"action": "people.buy_private", "params": {"good": q.id, "target": x.outlets[pick.selected].id}}))
			buy.disabled = not Game.can_act() or not q.afford or x.outlets.is_empty()
			c.add_child(Poster.actions([Cards.attach(pick, topic), Cards.attach(buy, topic)]))
			r.add_child(Poster.hold(Control.new(), 76))
		else:
			var b := Panels.act("people.buy_private", {"good": q.id}, Kit.t("ui.interest.buy"))
			b.disabled = b.disabled or not q.afford
			r.add_child(Poster.top(Poster.hold(b, 76)))
	else:
		r.add_child(Poster.hold(Control.new(), 76))
	return c
