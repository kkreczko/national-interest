extends PanelBase

const GROUPS := ["safety", "power", "dynasty", "show", "style"]
const PURPOSES := ["vote", "verdict", "silence", "article", "loyalty", "influence"]
var _purpose := "loyalty"

func title() -> String:
	return Kit.t("panel.interest")

func tabs() -> Array:
	return ["fortune", "private_offers", "private_deals", "exposure", "purchases"]

func fill(t: String) -> void:
	var x: Variant = await get_data("people.purse")
	if x == null:
		return
	if not x.ready:
		add(Kit.dim(Kit.t("ui.interest.closed"), 16))
		return
	match t:
		"fortune": _fortune(x)
		"private_offers": await _offers(x)
		"private_deals": _deals(x)
		"exposure": _exposure(x)
		"purchases": _purchases(x)

func _cash(v: float, topic := "", color := Look.TEXT) -> Label:
	return Kit.number(I18n.local(v), color, 16, topic)

func _place(e: Dictionary) -> Control:
	var b := Kit.entity(e.id, e.name, 15)
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	return b

func _told(topic: String, s: String) -> Label:
	var l := Kit.dim(s)
	Cards.attach(l, topic)
	return l

func _fortune(x: Dictionary) -> void:
	add(Kit.dim(Kit.t("ui.interest.about"), 15))
	add(Panels.person_row(x.person))
	add(Kit.flow([
		Kit.stat(Kit.t("ui.interest.purse"), I18n.local(x.total), Look.TEXT, "", "purse"),
		Kit.stat(Kit.t("ui.interest.purse_free"), I18n.local(x.free), Look.TEXT, "", "purse_free"),
		Kit.stat(Kit.t("ui.interest.purse_hidden"), I18n.local(x.hidden), Look.AMBER if x.hidden > 0 else Look.TEXT, "", "purse_hidden"),
	], 30))
	if not x.trophies.is_empty():
		section(Kit.t("ui.interest.trophies"))
		var shelf := Kit.flow([], 8)
		for t in x.trophies:
			shelf.add_child(Kit.card(Kit.text("★ " + str(t.name), 15, Look.AMBER, Look.ui_bold)))
			shelf.get_child(-1).size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		add(shelf)
	section(Kit.t("ui.interest.assets"), "purse")
	var rows := []
	for a in x.assets:
		var state: String = Kit.t("ui.interest.frozen") if a.frozen != null else Kit.t("ui.interest.declared" if a.declared else "ui.interest.hidden")
		var trace := Kit.bar(a.trace, Look.RED if not a.declared else Look.RULE, 8, 70)
		Cards.attach(trace, "asset_trace")
		rows.append([Kit.term(a.name, "holding." + str(a.kind), 16), _place(a.place), Kit.term(state, "asset_declaration", 14, Look.RED if a.frozen != null else (Look.TEXT_DIM if a.declared else Look.AMBER)), trace, _cash(a.value, "asset_value")])
	add(Kit.table([Kit.t("ui.interest.kind"), Kit.t("ui.interest.place"), Kit.t("ui.interest.status"), Kit.t("ui.interest.asset_trace"), Kit.t("ui.interest.value")], rows, [1, 0, 0, 0, 0], ["purse", "asset_value", "asset_declaration", "asset_trace", "asset_value"]))
	if not x.shares.is_empty():
		section(Kit.t("ui.interest.shares"), "holding.shares")
		for s in x.shares:
			var b := Kit.entity(s.firm.id, s.firm.name)
			add(Kit.row([Kit.wide(b), Kit.number(I18n.percent(s.share, 2), Look.TEXT_DIM, 15, "holding.shares"), _cash(s.value, "holding.shares"), Panels.act("people.trade_shares", {"firm": s.firm.id, "sell": true}, Kit.t("ui.interest.sell"))]))
	section(Kit.t("ui.interest.flow"))
	if x.flow.is_empty():
		add(Kit.dim(Kit.t("ui.first_month"), 15))
	for f in x.flow:
		add(Kit.row([Kit.wide(Kit.term(f.name, "purse_flow." + str(f.id), 16)), Kit.number(("+" if f.value > 0 else "") + I18n.local(f.value), Look.score(signf(f.value)), 16, "purse_flow." + str(f.id))]))
	if not x.debts.is_empty():
		section(Kit.t("ui.interest.debts"))
		add(Kit.dim(Kit.t("ui.interest.debts.about"), 14))
		for d in x.debts:
			add(Panels.person_row(d.who, _cash(d.amount, "private_deal", Look.RED)))
	section(Kit.t("ui.interest.move"))
	var waiting: Variant = await get_data("market.orders")
	var mine: Array = [] if waiting == null else waiting.orders.filter(func(o: Dictionary) -> bool: return str(o.who).begins_with("person:"))
	if not mine.is_empty():
		section(Kit.t("ui.exchange.private_orders"), "stock.order")
		for o in mine:
			var firm := str(o.firm)
			var link := Kit.link(o.name, func() -> void: Game.open_panel.emit("exchange", {"tab": "companies", "firm": firm}))
			Cards.attach(link, firm)
			add(Kit.row([Kit.wide(link), Kit.term(Kit.t("ui.exchange.buys" if o.buy else "ui.exchange.sells"), "stock.order", 14, Look.GREEN if o.buy else Look.RED), Kit.number("%s / %s" % [I18n.percent(o.done, 2), I18n.percent(o.share, 2)], Look.TEXT_DIM, 15, "stock.order"), Panels.act("market.cancel", {"order": int(o.id)}, Kit.t("ui.exchange.cancel"))]))
	add(Kit.flow([Panels.act("people.stash"), Panels.act("people.trade_shares"), Panels.act("people.donate"), Panels.act("people.fund_campaign")], 6))
	section(Kit.t("ui.interest.take"))
	add(Kit.row([Kit.wide(Kit.term(Kit.t("ui.interest.kickback"), "action.people.kickbacks", 16)), Kit.number(I18n.percent(x.kickback, 0), Look.RED if x.kickback > 0 else Look.TEXT, 16, "action.people.kickbacks"), Panels.act("people.kickbacks", {}, Kit.t("ui.interest.set"))]))
	for f in x.state_firms.slice(0, 5):
		add(Kit.row([Kit.wide(Kit.entity(f.id, f.name)), Kit.number(Kit.t("ui.interest.limit", {"sum": I18n.local(f.limit)}), Look.TEXT_DIM, 14, "action.people.skim"), Panels.act("people.skim", {"firm": f.id}, Kit.t("ui.interest.skim"))]))

func _offers(x: Dictionary) -> void:
	section(Kit.t("ui.interest.offers"), "private_offer")
	if x.offers.is_empty():
		add(Kit.dim(Kit.t("ui.interest.offers.none"), 15))
	for o in x.offers:
		var c := Kit.col(8)
		c.add_child(Panels.person_row(o.by, _cash(o.amount, "private_offer", Look.GREEN) if o.amount > 0 else null))
		c.add_child(Kit.para("„" + I18n.amounts(str(o.text)) + "”", 16, Look.TEXT, Look.serif))
		c.add_child(_told("private_offer", "%s · %s: %s · %s %s" % [str(o.name) + (": " + str(o.matter) if str(o.matter) != "" else ""), Kit.t("ui.interest.from"), o.from.name, Kit.t("ui.interest.until"), I18n.date(int(o.until))]))
		var b := Kit.flow([Panels.act("people.take_offer", {"offer": int(o.id)}, Kit.t("ui.interest.accept")), Panels.act("people.refuse_offer", {"offer": int(o.id), "report": false}, Kit.t("ui.interest.refuse"))], 6)
		if o.what != "obey":
			b.add_child(Panels.act("people.refuse_offer", {"offer": int(o.id), "report": true}, Kit.t("ui.interest.report")))
		b.add_child(Kit.button(Kit.t("ui.talk"), func() -> void: Game.open_panel.emit("talk", {"person": o.by.id})))
		Cards.attach(b.get_child(-1), "private_offer")
		c.add_child(b)
		add(Kit.card(c))
	section(Kit.t("ui.interest.pay"), "action.people.pay")
	add(Kit.dim(Kit.t("ui.interest.pay.about"), 15))
	var pick := OptionButton.new()
	for p in PURPOSES:
		pick.add_item(Kit.t("choice.pay.purpose." + p))
	pick.select(PURPOSES.find(_purpose))
	pick.item_selected.connect(func(i: int) -> void:
		_purpose = PURPOSES[i]
		reload())
	Cards.attach(pick, "action.people.pay")
	add(pick)
	var list: Variant = await get_data("people.bribable", {"purpose": _purpose})
	if list == null:
		return
	if list.is_empty():
		add(Kit.dim(Kit.t("ui.interest.pay.none"), 15))
	for p in list.slice(0, 25):
		if _purpose in ["vote", "verdict"]:
			for m in p.matters:
				var line := Kit.flow([], 6)
				line.add_child(Kit.para(str(m.title), 14, Look.TEXT_DIM))
				line.get_child(0).custom_minimum_size.x = 260
				line.add_child(Panels.act("people.pay", {"person": p.id, "purpose": _purpose, "matter": m.id, "against": false}, Kit.t("ui.interest.for")))
				line.add_child(Panels.act("people.pay", {"person": p.id, "purpose": _purpose, "matter": m.id, "against": true}, Kit.t("ui.interest.against")))
				add(Panels.person_row(p, line))
		else:
			var b := Panels.act("people.pay", {"person": p.id, "purpose": _purpose}, Kit.t("ui.interest.pay.do"))
			b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
			add(Panels.person_row(p, b))

func _deals(x: Dictionary) -> void:
	add(Kit.dim(Kit.t("ui.interest.deals.about"), 15))
	if x.deals.is_empty():
		add(Kit.dim(Kit.t("ui.interest.deals.none"), 15))
	for d in x.deals:
		var c := Kit.col(7)
		var tint: Color = {"pending": Look.AMBER, "broken": Look.RED, "out": Look.RED}.get(d.state, Look.TEXT_DIM)
		c.add_child(Kit.row([Kit.para(str(d.name) + (": " + str(d.matter) if str(d.matter) != "" else ""), 17, Look.TEXT, Look.ui_bold), Kit.term(d.state_name, "private_deal", 14, tint), Kit.number(("−" if d.given else "+") + I18n.local(d.amount), Look.RED if d.given else Look.GREEN, 17, "private_deal")]))
		if d["with"].has("position"):
			c.add_child(Panels.person_row(d["with"]))
		else:
			c.add_child(Kit.entity(d["with"].id, d["with"].name))
		c.add_child(_told("private_deal", "%s %s%s" % [Kit.t("ui.interest.since"), I18n.date(int(d.since)), " · " + Kit.t("ui.interest.due") + " " + I18n.date(int(d.due)) if d.state == "pending" else ""]))
		if d.rest > 0:
			c.add_child(Kit.row([Kit.wide(Kit.term(Kit.t("ui.interest.rest"), "private_deal", 14, Look.TEXT_DIM)), _cash(d.rest, "private_deal")]))
		if d.leaker != null:
			c.add_child(Kit.para(Kit.t("ui.interest.leaker", {"name": d.leaker.name}), 15, Look.RED, Look.ui_bold))
		c.add_child(Kit.term(Kit.t("ui.interest.knows"), "private_deal", 14, Look.TEXT_DIM))
		if d.knows.is_empty():
			c.add_child(Kit.dim(Kit.t("ui.interest.knows.none")))
		for k in d.knows:
			var feel := Kit.signed_bar(k.feel, 80)
			Cards.attach(feel, "opinion", k.id)
			c.add_child(Kit.row([Kit.wide(Kit.entity(k.id, k.name, 15)), Kit.text(Kit.t("ui.interest.dead") if k.dead else str(k.position), 13, Look.TEXT_DIM), feel]))
		if d.state == "pending" and not d.given:
			c.add_child(Kit.flow([Panels.act("people.renege", {"deal": int(d.id)})]))
		add(Kit.card(c))

func _exposure(x: Dictionary) -> void:
	add(Kit.flow([
		Kit.stat(Kit.t("ui.interest.purse_risk"), I18n.percent(x.exposure.value, 0), Look.score(0.4 - x.exposure.value * 2.0), "", "purse_risk"),
		Kit.stat(Kit.t("ui.interest.purse_clean"), I18n.percent(x.clean, 0), Look.score(x.clean), "", "purse_clean"),
		Kit.stat(Kit.t("ui.interest.purse_escape"), I18n.percent(x.fall.coup_escape, 0), Look.TEXT, "", "purse_escape"),
	], 30))
	section(Kit.t("ui.interest.why"), "purse_risk")
	if x.exposure.reasons.is_empty():
		add(Kit.dim(Kit.t("ui.interest.why.none"), 15))
	for r in x.exposure.reasons:
		var v: float = r.value
		add(Kit.row([Cards.attach(Kit.para(r.text, 15), "purse_risk"), Cards.attach(Kit.bar(absf(v) * 2.0, Look.RED if v > 0 else Look.GREEN, 8, 110), "purse_risk"), Kit.fixed(Kit.number(Kit.signed(v), Look.RED if v > 0 else Look.GREEN, 16, "purse_risk"), 60)]))
	section(Kit.t("ui.interest.country"))
	add(Kit.meter(Kit.t("ui.interest.lawlessness"), x.corruption, Look.AMBER, "", "lawlessness"))
	add(Kit.meter(Kit.t("ui.interest.prosecution"), x.law, Look.BLUE, "", "prosecution"))
	section(Kit.t("ui.interest.declaration"), "asset_declaration")
	add(Cards.attach(Kit.para(Kit.t("ui.interest.filed", {"date": I18n.date(int(x.filed))}) if x.filed != null else Kit.t("ui.interest.unfiled"), 15), "asset_declaration"))
	add(Kit.flow([Panels.act("people.declaration", {"honest": true}, Kit.t("ui.interest.honest")), Panels.act("people.declaration", {"honest": false}, Kit.t("ui.interest.dishonest"))], 6))
	section(Kit.t("ui.interest.probes"))
	if x.probes.is_empty():
		add(Kit.dim(Kit.t("ui.interest.probes.none"), 15))
	for p in x.probes:
		var c := Kit.col(6)
		c.add_child(Panels.person_row(p.who, Kit.term(p.stage_name, "prosecution", 15, Look.RED if p.ours else Look.TEXT_DIM, Look.ui_bold)))
		c.add_child(_told("prosecution", "%s · %s %s" % [p.by, Kit.t("ui.interest.since"), I18n.date(int(p.since))]))
		if p.taken > 0:
			c.add_child(Kit.row([Kit.wide(Kit.term(Kit.t("ui.interest.taken"), "prosecution", 14, Look.TEXT_DIM)), _cash(p.taken, "prosecution")]))
		if p.stage in ["inquiry", "charged"]:
			c.add_child(Kit.flow([Panels.act("people.drop_probe", {"probe": int(p.id)})]))
		add(Kit.card(c))
	add(Kit.flow([Panels.act("people.probe")]))

func _purchases(x: Dictionary) -> void:
	add(Kit.row([Kit.wide(Kit.stat(Kit.t("ui.interest.purse_free"), I18n.local(x.free), Look.TEXT, "", "purse_free"))]))
	for g in GROUPS:
		section(Kit.t("ui.interest.group." + g))
		if g == "style":
			add(Kit.dim(Kit.t("ui.interest.style.about"), 15))
		for q in x.goods:
			if q.group == g:
				add(_good(q, x))

func _good(q: Dictionary, x: Dictionary) -> Control:
	var c := Kit.col(5)
	var had: bool = not q.owned.is_empty()
	c.add_child(Kit.row([Kit.wide(Kit.term(q.name, "private_good." + str(q.id), 17, Look.TEXT, Look.ui_bold)), Kit.number(I18n.local(q.price) if q.price > 0 else Kit.t("ui.interest.free"), Look.TEXT if q.afford else Look.RED, 16, "private_good." + str(q.id))]))
	c.add_child(Kit.dim(q.about))
	if q.upkeep > 0:
		c.add_child(Kit.row([Kit.wide(Kit.term(Kit.t("ui.interest.upkeep"), "private_upkeep", 13, Look.TEXT_DIM)), Kit.number(I18n.local(q.upkeep), Look.TEXT_DIM, 14, "private_upkeep")]))
	for o in q.owned:
		c.add_child(Kit.row([Kit.wide(Kit.text("✓ " + Kit.t("ui.interest.owned") + (": " + str(o.target.name) if o.target != null else ""), 15, Look.GREEN, Look.ui_bold)), Kit.text(Kit.t("ui.interest.known"), 14, Look.RED) if o.out else Kit.gap(0)]))
	if q.barred != null:
		c.add_child(Kit.para(I18n.error(str(q.barred)), 14, Look.AMBER))
	elif not had or q.many:
		if q.target == "media":
			var pick := OptionButton.new()
			for m in x.outlets:
				pick.add_item(m.name)
			Cards.attach(pick, "private_good.newspaper")
			var buy := Kit.button(Kit.t("ui.interest.buy"), func() -> void:
				if pick.selected >= 0:
					Game.open_panel.emit("action", {"action": "people.buy_private", "params": {"good": q.id, "target": x.outlets[pick.selected].id}}))
			buy.disabled = not Game.can_act() or not q.afford or x.outlets.is_empty()
			Cards.attach(buy, "private_good.newspaper")
			c.add_child(Kit.row([Kit.wide(pick), buy]))
		else:
			var b := Panels.act("people.buy_private", {"good": q.id}, Kit.t("ui.interest.buy"))
			b.disabled = b.disabled or not q.afford
			c.add_child(Kit.flow([b]))
	return Kit.card(c)
