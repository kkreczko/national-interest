class_name GoodsPage
extends RefCounted

const TALL := 300.0
const INPUTS := 7
const MAKERS := 5
const USERS := 7
const GOODS := 9
const STATES := 6
const WAYS := 5
const SHORT := 0.005
const MOVED := 0.05
const HALF := 0.5
const FULL := 1300.0
static var _group := ""
static var _find := ""
static var usual := 0.0

static func ink() -> Color:
	return Book.ink("economy")

static func sold() -> Color:
	return Book.ink("world")

static func small(words: String, tone := Look.TEXT_DIM) -> Label:
	var l := Kit.text(words, 13, tone)
	l.clip_text = true
	l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return l

static func _full(l: Label) -> void:
	l.clip_text = false
	l.text_overrun_behavior = TextServer.OVERRUN_NO_TRIMMING

static func lean(p: PanelBase, v: float) -> String:
	return p._cash(v).replace(" " + str(p._money.code), "")

static func _held(c: Control, wide: float) -> Control:
	c.custom_minimum_size.x = wide
	c.size_flags_horizontal = Control.SIZE_FILL
	return c

static func year(g: Dictionary) -> Control:
	var tone := hue(float(g.price_change))
	return MarketPage.figure(by(g.price_change), "good.price_year/" + str(g.id), "", Look.TEXT if tone == Look.TEXT_DIM else tone)

static func worth(words: String) -> Label:
	var l := Kit.text(words, 16, Look.TEXT, Look.condensed_bold)
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return l

static func by(v: float) -> String:
	return Kit.signed(v) + "%"

static func hue(v: float) -> Color:
	return Look.fill(Look.RED) if v > maxf(usual, 0.0) + 0.02 else Look.GREEN if v < -0.01 else Look.TEXT_DIM

static func state_of(change: float, shortage: float) -> Control:
	var r := Kit.row([small(Kit.t("goods.price.year", {"n": by(change)}), hue(change))], 8)
	_full(r.get_child(0))
	r.mouse_filter = Control.MOUSE_FILTER_IGNORE
	if shortage > SHORT:
		var s := small(Kit.t("goods.short", {"n": I18n.percent(shortage, 0)}), Look.fill(Look.RED))
		s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		r.add_child(s)
	return r

static func chain_button(p: PanelBase, args: Dictionary) -> Control:
	return Cards.skip(Kit.button(Kit.t("goods.chain.open"), func() -> void: open_chain(p, args)))

static func open_chain(p: PanelBase, args: Dictionary) -> void:
	if p.has_meta("view"):
		Game.open_panel.emit("economy", args.merged({"tab": "goods_chain"}))
		return
	p.args = args.duplicate()
	p.tab = "goods_chain"
	p.reload()

static func open_good(p: PanelBase, id: String) -> void:
	if p.has_meta("view"):
		Game.open_panel.emit("economy", {"tab": "goods", "good": id})
		return
	p.args = {"good": id}
	p.tab = "goods"
	p.reload()

static func list(p: PanelBase) -> void:
	var x: Variant = await p.get_data("economy.goods")
	if x == null:
		return
	p._take(x)
	usual = float(x.usual)
	var goods: Array = x.goods
	var count := func(f: Callable) -> String: return str(goods.filter(f).size())
	var full := p.size.x >= FULL
	var now := p.serial()
	p.resized.connect(func() -> void:
		if now == p.serial() and (p.size.x >= FULL) != full:
			p.reload())
	p.add(Cards.skip(Poster.facts([
		Poster.fact(str(goods.size()), Kit.t("goods.count")),
		Poster.fact(count.call(func(g: Dictionary) -> bool: return float(g.import_share) > HALF), Kit.t("goods.count.abroad")),
		Poster.fact(count.call(func(g: Dictionary) -> bool: return float(g.price_change) > MOVED), Kit.t("goods.count.dearer")),
		Poster.fact(count.call(func(g: Dictionary) -> bool: return float(g.price_change) < -MOVED), Kit.t("goods.count.cheaper")),
		Poster.fact(count.call(func(g: Dictionary) -> bool: return float(g.shortage) > SHORT), Kit.t("goods.count.short")),
	], 5)))
	if not await p.breathe():
		return
	_moving(p, goods)
	var box := Kit.col(18)
	var drawn := [0]
	var draw := func() -> void:
		drawn[0] += 1
		var own: int = drawn[0]
		Kit.clear(box)
		for g: Dictionary in x.groups:
			if _group != "" and _group != str(g.id):
				continue
			var rows: Array = goods.filter(func(y: Dictionary) -> bool: return y.category == g.id and (_find == "" or str(y.name).to_lower().contains(_find.to_lower())))
			if not rows.is_empty():
				if not await p.breathe() or own != drawn[0]:
					return
				box.add_child(_group_of(p, g, rows, full))
	var find := LineEdit.new()
	find.placeholder_text = Kit.t("goods.find")
	find.text = _find
	find.custom_minimum_size.x = 260
	find.text_changed.connect(func(s: String) -> void:
		_find = s
		draw.call())
	var pick := OptionButton.new()
	pick.add_item(Kit.t("goods.every"))
	for i in x.groups.size():
		pick.add_item(Poster.capital(str(x.groups[i].name)))
		if str(x.groups[i].id) == _group:
			pick.select(i + 1)
	pick.item_selected.connect(func(i: int) -> void:
		_group = "" if i == 0 else str(x.groups[i - 1].id)
		draw.call())
	var keys: Array = [_key(ink(), "goods.key.made"), _key(Look.TEXT, "goods.key.bought"), _key(Look.TEXT_DIM, "goods.key.used"), _key(sold(), "goods.key.sold")]
	p.add(Kit.row([Cards.skip(pick), Cards.skip(find)] + ([Kit.fill()] + keys if full else []), 16))
	if not full:
		p.add(Kit.row(keys, 16))
	p.add(box)
	await draw.call()
	if not await p.breathe():
		return
	p.add(Poster.note(Kit.t("goods.amounts", {"code": p._money.code}) + " " + Kit.t("eco.price.about")))

static func _key(tone: Color, words: String) -> Control:
	var c := ColorRect.new()
	c.color = tone
	c.custom_minimum_size = Vector2(12, 12)
	c.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return Cards.skip(Kit.row([c, Kit.text(Kit.t(words), 13, Look.TEXT_DIM)], 6))

static func _moving(p: PanelBase, goods: Array) -> void:
	var force := func(g: Dictionary) -> float: return g.next.reduce(func(n: float, t: Dictionary) -> float: return maxf(n, absf(float(t.push)) + float(g.shortage) * float(t.share)), 0.0)
	var top: Array = goods.filter(func(g: Dictionary) -> bool: return force.call(g) > 0.003)
	if top.is_empty():
		return
	top.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return force.call(a) > force.call(b))
	p.section(Kit.t("goods.moving"))
	p.add(Poster.note(Kit.t("goods.moving.about")))
	for g: Dictionary in top.slice(0, 6):
		var id := str(g.id)
		var row := Kit.row([_held(MarketPage.cut(MarketPage.good_link(p, g)), 210.0), _held(year(g), 58.0), Poster.hold(Sign.of("onward", 11.0, ink()), 16)], 12)
		var on := Kit.flow([], 20)
		on.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for t: Dictionary in g.next:
			on.add_child(Kit.row([MarketPage.good_link(p, t), Cards.skip(small(Kit.t("goods.passes", {"n": by(float(t.push))}) if absf(float(t.push)) >= 0.0005 else Kit.t("goods.of_cost", {"n": I18n.percent(t.share, 0)}), Look.fill(Look.RED) if float(t.push) > 0.0005 else Look.GREEN if float(t.push) < -0.0005 else Look.TEXT_DIM))], 7))
		for c: Control in on.get_children():
			c.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
			_full(c.get_child(1))
		row.add_child(on)
		row.add_child(Cards.skip(Kit.link(Kit.t("goods.follow"), open_chain.bind(p, {"good": id}), 15)))
		p.add(row)

static func _group_of(p: PanelBase, g: Dictionary, goods: Array, full: bool) -> Control:
	var most: float = goods.reduce(func(n: float, y: Dictionary) -> float: return maxf(n, maxf(float(y.output) + float(y.imports), float(y.demand) + float(y.exports))), 1e-9)
	var rows: Array = []
	for y: Dictionary in goods:
		var id := str(y.id)
		var name := Kit.row([MarketPage.cut(MarketPage.good_link(p, y))], 6)
		if y.capped or float(y.black_market) > 0.05:
			name.add_child(Cards.attach(Sign.of("stamp" if y.capped else "mask", 14, Look.RED), "price_cap" if y.capped else "black_market"))
		var bars := Kit.col(2)
		bars.add_child(ScaleBar.of([[float(y.output), ink()], [float(y.imports), Look.TEXT]], most, [], 7.0))
		bars.add_child(ScaleBar.of([[float(y.demand), Look.TEXT_DIM], [float(y.exports), sold()]], most, [], 7.0))
		for b: Control in bars.get_children():
			b.custom_minimum_size.y = 7.0
		var next := Kit.row([], 10)
		for t: Dictionary in y.next.slice(0, 1):
			next.add_child(Kit.wide(Kit.row([MarketPage.cut(MarketPage.good_link(p, t)), Cards.skip(Kit.text(I18n.percent(t.share, 0), 13, Look.TEXT_DIM))], 4)))
		rows.append({"cells": [name, Cards.attach(bars, "good.output/" + id),
			MarketPage.figure(lean(p, y.output), "good.output/" + id), MarketPage.figure(lean(p, y.demand), "good.demand/" + id), MarketPage.figure(lean(p, y.imports), "good.imports/" + id), MarketPage.figure(lean(p, y.exports), "good.exports/" + id),
			MarketPage.figure(I18n.percent(y.price, 0), "good.price/" + id), year(y),
			MarketPage.figure(I18n.num(y.stock_weeks, 1), "good.stock/" + id) if y.stock_weeks != null else MarketPage.none(),
			MarketPage.figure(I18n.percent(y.shortage, 0), "good.shortage/" + id, "", Look.fill(Look.RED)) if float(y.shortage) > SHORT else MarketPage.none(), next],
			"by": [str(y.name), float(y.output) + float(y.imports), float(y.output), float(y.demand), float(y.imports), float(y.exports), float(y.price), float(y.price_change), float(y.stock_weeks) if y.stock_weeks != null else -1.0, float(y.shortage), float(y.next[0].share) if not y.next.is_empty() else 0.0]})
	var heads: Array = [{"name": Kit.t("eco.good")}, {"name": Kit.t("goods.balance"), "wide": 150.0, "topic": "good.output"},
		{"name": Kit.t("goods.made"), "wide": 74.0, "figure": true, "topic": "good.output"}, {"name": Kit.t("goods.used"), "wide": 74.0, "figure": true, "topic": "good.demand"}, {"name": Kit.t("eco.imports"), "wide": 74.0, "figure": true, "topic": "good.imports"}, {"name": Kit.t("eco.exports"), "wide": 74.0, "figure": true, "topic": "good.exports"},
		{"name": Kit.t("eco.price"), "wide": 50.0, "figure": true, "topic": "good.price"}, {"name": Kit.t("eco.year"), "wide": 58.0, "figure": true, "topic": "good.price_year"}, {"name": Kit.t("goods.weeks"), "wide": 54.0, "figure": true, "topic": "good.stock"}, {"name": Kit.t("eco.shortage"), "wide": 58.0, "figure": true, "topic": "good.shortage"},
		{"name": Kit.t("goods.into"), "wide": 236.0}]
	if not full:
		heads[1].wide = 90.0
		for at: int in [10, 8]:
			heads.remove_at(at)
			for r: Dictionary in rows:
				r.cells[at].free()
				r.cells.remove_at(at)
				r.by.remove_at(at)
	var c := Kit.col(6)
	c.add_child(Cards.skip(Kit.row([Kit.text(Poster.capital(str(g.name)), 21, Look.TEXT, Look.ui_bold), Kit.text(Kit.t("goods.group.sum", {"made": p._cash(g.output), "used": p._cash(g.demand), "in": p._cash(g.imports), "out": p._cash(g.exports)}), 14, Look.TEXT_DIM)], 16)))
	c.add_child(Ledger.of(heads, rows, 3))
	return c

static func good(p: PanelBase) -> void:
	var g: Variant = await p.get_data("economy.good_flow", {"good": p.args.good})
	if g == null:
		return
	MarketPage.coin(p, g)
	usual = float(g.usual)
	var id := str(g.id)
	MarketPage.back(p, Poster.capital(str(g.name)))
	var weeks := func(v: Variant) -> String: return I18n.num(float(v), 1) + " " + Kit.t("unit.weeks")
	var facts: Array = [
		Poster.fact(p._cash(g.output), Kit.t("goods.made"), "good.output/" + id),
		Poster.fact(p._cash(g.demand), Kit.t("goods.used"), "good.demand/" + id),
		Poster.fact(p._cash(g.imports), Poster.capital(Kit.t("eco.imports")), "good.imports/" + id),
		Poster.fact(p._cash(g.exports), Poster.capital(Kit.t("eco.exports")), "good.exports/" + id)]
	if g.stock_weeks != null:
		facts.append(Poster.fact(weeks.call(g.stock_weeks), Poster.capital(Kit.t("eco.stock")), "good.stock/" + id))
	if g.reserve_weeks != null:
		facts.append(Poster.fact(weeks.call(g.reserve_weeks), Poster.capital(Kit.t("eco.reserve")), "good.reserve/" + id))
	facts.append(Poster.fact(I18n.percent(g.shortage, 0) if float(g.shortage) > SHORT else Kit.t("goods.none"), Kit.t("goods.lacking"), "good.shortage/" + id))
	var left := Kit.col(14)
	left.add_child(Poster.lead(I18n.percent(g.price, 0), Kit.t("goods.lead", {"year": by(g.price_change), "world": I18n.percent(g.world_price, 0)}), 0, 0, "good.price/" + id))
	left.add_child(Poster.facts(facts, 4))
	var head := Kit.row([Kit.wide(left, 1.5)], 30)
	if g.course != null and g.course.size() > 2:
		var line := Lines.of([{"values": g.course, "tone": ink(), "main": true}], Game.date() - g.course.size() + 1, func(v: float) -> String: return I18n.percent(v, 0), false, 130.0)
		line.set_meta("called", Kit.t("eco.price"))
		head.add_child(Kit.wide(Cards.attach(line, "good.price/" + id)))
	p.add(head)
	var moves: Array = [chain_button(p, {"good": id}), Cards.skip(Kit.button(Kit.t("ui.on_map"), func() -> void: Game.show_layer("flow_good", {"good": id})))]
	if g.course != null:
		moves.append(Cards.skip(Kit.button(Kit.t("goods.why"), func() -> void: Game.open_panel.emit("chronicle", {"tab": "why", "figure": "good.price/" + id}))))
	p.add(Poster.actions(moves))
	if Game.can_act():
		p.offer([Panels.act("economy.reserve", {"good": g.id})] + ([] if Game.action_def("nations.contract").is_empty() else [Panels.act("nations.contract", {"good": g.id})]))
	p.section(Kit.t("goods.flow"))
	if [g.output, g.demand, g.imports, g.exports].all(func(x: Variant) -> bool: return float(x) <= 0.0):
		p.add(Poster.note(Kit.t("goods.absent")))
	else:
		p.add(Poster.note(Kit.t("goods.flow.about")))
		p.add(Export.coin(_flow(p, g), p._money))
	if g.course != null:
		var w: Variant = await p.get_data("explain.why", {"figure": "good.price/" + id, "lang": I18n.lang, "months": 12})
		if w != null and not w.touches.moved.is_empty():
			p.section(Kit.t("goods.price.moved"))
			for r: Control in Moved.rows({"months": w.touches.months, "money": w.touches.money, "moved": w.touches.moved, "builds": []}, str(w.subject)):
				p.add(r)
	if not g.firms.is_empty():
		p.section(Kit.t("tab.firms"))
		p.add(IndustryPage.firm_table(p, g.firms))

static func _node(key: String, col: int, name: String, head: Control, value: String, lines: Array, tone: Color, topic := "", hot := false) -> Dictionary:
	var items: Array = [MarketPage.whole(head)]
	if value != "":
		items.append(worth(value))
	items.append_array(lines)
	var b := Loom.block(items, Look.fill(Look.RED), hot)
	if topic != "":
		Cards.attach(b, topic)
	else:
		Cards.skip(b)
	return {"key": key, "col": col, "name": name, "body": b, "tone": tone}

static func plain(words: String) -> Label:
	return Kit.para(words, 15, Look.TEXT, Look.ui_medium)

static func good_name(p: PanelBase, id: String, name: String, size := 15) -> Button:
	var b := Kit.link(Poster.capital(name), open_good.bind(p, id), size)
	Cards.attach(b, "good.price/" + id)
	return b

static func trade_name(p: PanelBase, id: String, name: String) -> Button:
	var b: Button = p._go("industry", "industry", id, Poster.capital(name), "industry.output/" + id)
	b.add_theme_font_size_override("font_size", Look.sized(15))
	return b

static func _rest(n: int) -> Label:
	return Kit.para(Kit.t("goods.others", {"n": n}), 14, Look.TEXT_DIM)

static func _flow(p: PanelBase, g: Dictionary) -> Loom:
	var id := str(g.id)
	var nodes: Array = []
	var ties: Array = []
	var made := ink()
	var whole := maxf(maxf(float(g.output) + float(g.imports), float(g.demand) + float(g.exports)), 1e-9)
	var scale := TALL / whole
	var tie := func(from: String, to: String, v: float, tone: Color, words := "") -> void:
		if v > 0.0:
			ties.append({"from": from, "to": to, "a": v * scale, "b": v * scale, "value": v, "tone": tone, "words": words, "full": p._cash(v)})
	_makers(p, g, nodes, tie)
	_states(p, g, nodes, tie, "suppliers", -1)
	var hub := [worth(I18n.percent(g.price, 0)), state_of(float(g.price_change), float(g.shortage))]
	if g.stock_weeks != null:
		hub.append(small(Kit.t("goods.weeks.of", {"n": I18n.num(g.stock_weeks, 1)})))
	hub.append(small(Kit.t("goods.from_abroad", {"n": I18n.percent(g.import_share, 0)})))
	var heart := _node("good", 0, Poster.capital(str(g.name)), Kit.para(Poster.capital(str(g.name)), 18, Look.TEXT, Look.ui_bold), "", hub, Look.TEXT, "good.price/" + id, float(g.shortage) > SHORT)
	heart.hub = true
	nodes.append(heart)
	_users(p, g, nodes, tie)
	_states(p, g, nodes, tie, "buyers", 1)
	return Loom.of(nodes, ties, {-2: Kit.t("goods.col.inputs"), -1: Kit.t("goods.col.makers"), 0: Kit.t("goods.col.good"), 1: Kit.t("goods.col.users"), 2: Kit.t("goods.col.goods")}, 250.0)

static func _makers(p: PanelBase, g: Dictionary, nodes: Array, tie: Callable) -> void:
	var makers: Array = g.makers
	makers.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.value) > float(b.value))
	var shown := {}
	for m: Dictionary in makers.slice(0, MAKERS):
		shown[m.id] = true
	var fed: Array = g.inputs
	var wide: Array = fed.slice(0, INPUTS if fed.size() <= INPUTS else INPUTS - 1)
	var put := func(i: Dictionary, key: String) -> void:
		for t: Dictionary in i.into:
			tie.call(key, "made:" + str(t.id) if shown.has(t.id) else "made:", float(t.value), Look.fill(Look.RED) if float(i.get("shortage", 0.0)) > SHORT else Look.TEXT_DIM)
	for i: Dictionary in wide:
		nodes.append(_node("in:" + str(i.id), -2, Poster.capital(str(i.name)), good_name(p, str(i.id), str(i.name)), p._cash(i.value), [state_of(float(i.price_change), float(i.shortage))], Look.TEXT_DIM, "good.price/" + str(i.id), float(i.shortage) > SHORT))
		put.call(i, "in:" + str(i.id))
	if fed.size() > wide.size():
		var late: Array = fed.slice(wide.size())
		nodes.append(_node("in:", -2, Kit.t("goods.others", {"n": late.size()}), _rest(late.size()), p._cash(late.reduce(func(n: float, i: Dictionary) -> float: return n + float(i.value), 0.0)), [], Look.TEXT_DIM))
		for i: Dictionary in late:
			put.call(i, "in:")
	for m: Dictionary in makers.slice(0, MAKERS):
		var lines: Array = []
		for f: Dictionary in m.firms.slice(0, 3):
			var b: Button = p._go("firms", "firm", str(f.id), str(f.name), str(f.id))
			b.add_theme_font_size_override("font_size", Look.sized(13))
			lines.append(Kit.row([MarketPage.cut(b), Cards.skip(Kit.text(I18n.percent(f.share, 0), 13, Look.TEXT_DIM))], 6))
		if m.firms.is_empty():
			lines.append(small(Kit.t("goods.no_firm")))
		elif int(m.count) > 3:
			lines.append(small(Kit.t("goods.more_firms", {"n": int(m.count) - 3})))
		nodes.append(_node("made:" + str(m.id), -1, Poster.capital(str(m.name)), trade_name(p, str(m.id), str(m.name)), p._cash(m.value), lines, ink(), "industry.output/" + str(m.id)))
		tie.call("made:" + str(m.id), "good", float(m.value), ink())
	if makers.size() > MAKERS:
		var late: Array = makers.slice(MAKERS)
		var v: float = late.reduce(func(n: float, m: Dictionary) -> float: return n + float(m.value), 0.0)
		nodes.append(_node("made:", -1, Kit.t("goods.others", {"n": late.size()}), _rest(late.size()), p._cash(v), [], ink()))
		tie.call("made:", "good", v, ink())

static func _users(p: PanelBase, g: Dictionary, nodes: Array, tie: Callable) -> void:
	var id := str(g.id)
	var use := {}
	for u: Dictionary in g.use:
		use[u.id] = u
	var named: Array = g.users.slice(0, USERS)
	var goods := {}
	for u: Dictionary in named:
		var key := "use:" + str(u.id)
		nodes.append(_node(key, 1, Poster.capital(str(u.name)), trade_name(p, str(u.id), str(u.name)), p._cash(u.value), [small(Kit.t("goods.part", {"n": I18n.percent(float(u.value) / maxf(float(g.demand), 1e-9), 0)}))], Look.TEXT_DIM, "good.use/%s:industry" % id))
		tie.call("good", key, float(u.value), Look.TEXT_DIM)
		for o: Dictionary in u.goods:
			if str(o.id) == id or float(o.share) <= 0.0:
				continue
			var x: Dictionary = goods.get_or_add(str(o.id), {"good": o, "value": 0.0, "from": []})
			x.value += float(u.value) * float(o.share)
			x.from.append([key, float(u.value) * float(o.share)])
	var rest: float = float(use.industry.value) - named.reduce(func(n: float, u: Dictionary) -> float: return n + float(u.value), 0.0) if use.has("industry") else 0.0
	if rest > float(g.demand) * 0.003:
		nodes.append(_node("use:", 1, Kit.t("goods.other_trades"), Kit.para(Kit.t("goods.other_trades"), 14, Look.TEXT_DIM), p._cash(rest), [], Look.TEXT_DIM, "good.use/%s:industry" % id))
		tie.call("good", "use:", rest, Look.TEXT_DIM)
	for k: String in ["households", "government", "investment"]:
		if use.has(k) and float(use[k].value) > float(g.demand) * 0.002:
			nodes.append(_node("use:" + k, 1, Poster.capital(str(use[k].name)), plain(Poster.capital(str(use[k].name))), p._cash(use[k].value), [small(Kit.t("goods.part", {"n": I18n.percent(float(use[k].value) / maxf(float(g.demand), 1e-9), 0)}))], Look.TEXT, "good.use/%s:%s" % [id, k]))
			tie.call("good", "use:" + k, float(use[k].value), Look.TEXT)
	var order: Array = goods.values()
	order.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.value) > float(b.value))
	for x: Dictionary in order.slice(0, GOODS):
		var o: Dictionary = x.good
		nodes.append(_node("to:" + str(o.id), 2, Poster.capital(str(o.name)), good_name(p, str(o.id), str(o.name)), "", [state_of(float(o.price_change), float(o.shortage))], Look.TEXT_DIM, "good.price/" + str(o.id), float(o.shortage) > SHORT))
		for f: Array in x.from:
			tie.call(f[0], "to:" + str(o.id), f[1], Look.TEXT_DIM)

static func nation(p: PanelBase, x: Dictionary) -> Control:
	var c: int = p._number(x)
	var b := Kit.link(Game.country_name(c), func() -> void: Game.open_panel.emit("country", {"country": c}), 15)
	Cards.attach(b, "country:%d" % c)
	return Kit.row([Panels.swatch(c, 19), MarketPage.whole(b)], 5)

static func way_name(w: Dictionary) -> String:
	return Kit.t("goods.way." + str(w.kind))

static func way_lines(w: Dictionary) -> Array:
	var out: Array = []
	if w.has("over"):
		out.append(small(Kit.t("goods.way.over", {"name": w.over.name})))
	if w.get("closed", false):
		out.append(small(Kit.t("goods.way.closed"), Look.fill(Look.RED)))
	elif w.has("load"):
		out.append(small(Kit.t("goods.way.load", {"n": I18n.percent(w.load, 0)}), Look.fill(Look.RED) if float(w.load) > 0.97 else Look.TEXT_DIM))
	return out

static func _states(p: PanelBase, g: Dictionary, nodes: Array, tie: Callable, side: String, way: int) -> void:
	var all: float = float(g.imports if way < 0 else g.exports)
	if all <= 0.0 or g[side].is_empty():
		return
	var id := str(g.id)
	var tone := Look.TEXT if way < 0 else sold()
	var ways := {}
	var states: Array = []
	var left := 1.0
	var join := func(a: String, b: String, v: float) -> void:
		if way < 0:
			tie.call(a, b, v, tone)
		else:
			tie.call(b, a, v, tone)
	for s: Dictionary in g[side].slice(0, STATES):
		var v := all * float(s.share)
		left -= float(s.share)
		var w: Dictionary = s.way
		var key := str(w.kind) + ":" + str(w.at.id if w.has("at") else "")
		var deal := "good.%s/%s:%d" % ["from" if way < 0 else "to", id, p._number(s)]
		states.append([s, v, deal, key])
		if str(w.kind) != "none":
			var x: Dictionary = ways.get_or_add(key, {"way": w, "value": 0.0})
			x.value += v
	var order: Array = ways.keys()
	order.sort_custom(func(a: String, b: String) -> bool: return float(ways[a].value) > float(ways[b].value))
	for k: String in order:
		var w: Dictionary = ways[k].way
		var head: Control = plain(way_name(w))
		if w.has("at"):
			var at: Control = Kit.entity(str(w.at.id), Poster.capital(str(w.at.name)), 15) if str(w.at.id).begins_with("region:") else plain(str(w.at.name))
			head = Kit.col(-2)
			head.add_child(Kit.text(way_name(w), 13, Look.TEXT_DIM))
			head.add_child(MarketPage.whole(at))
		nodes.append(_node("way%d:%s" % [way, k], way, way_name(w) + (" " + str(w.at.name) if w.has("at") else ""), head, p._cash(ways[k].value), way_lines(w), tone, "", w.get("closed", false)))
		join.call("way%d:%s" % [way, k], "good", float(ways[k].value))
	for s: Array in states:
		var x: Dictionary = s[0]
		var key := "state%d:%s" % [way, x.id]
		var bare: bool = str(x.way.kind) == "none"
		var lines: Array = [small(Kit.t("goods.part.in" if way < 0 else "goods.part.out", {"n": I18n.percent(x.share, 0)}))]
		if not bare and x.way.has("km"):
			lines.append(small(Kit.t("goods.km", {"n": I18n.num(x.way.km, 0)})))
		nodes.append(_node(key, way if bare else way * 2, str(x.name), nation(p, x), p._cash(s[1]), lines, tone, s[2], float(x.relation) < -25.0))
		join.call(key, "good" if bare else "way%d:%s" % [way, s[3]], float(s[1]))
	if left > 0.01:
		var v := all * left
		nodes.append(_node("state%d:" % way, way, Kit.t("goods.other_states"), Kit.para(Kit.t("goods.other_states"), 14, Look.TEXT_DIM), p._cash(v), [], tone, "good.%s/%s" % ["imports" if way < 0 else "exports", id]))
		join.call("state%d:" % way, "good", v)
