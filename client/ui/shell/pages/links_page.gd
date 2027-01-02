class_name LinksPage
extends RefCounted

const TALL := 62.0
const KINDS := ["good", "industry", "firm"]
const PASSED := 0.0005
const SHORT := 0.005
static var _up := 1
static var _down := 3
static var _last := {}

static func _asked(p: PanelBase) -> Dictionary:
	for k: String in KINDS:
		if p.args.has(k):
			_last = {k: p.args[k]}
			return _last
	return _last

static func _first(p: PanelBase) -> Dictionary:
	var x: Variant = await p.get_data("economy.goods")
	if x == null or x.goods.is_empty():
		return {}
	var top: Dictionary = x.goods.reduce(func(a: Dictionary, b: Dictionary) -> Dictionary: return b if b.stock_weeks != null and not b.next.is_empty() and (a.stock_weeks == null or float(b.imports) > float(a.imports)) else a)
	return {"good": str(top.id)}

static func to(p: PanelBase, args: Dictionary) -> void:
	p.args = args
	p.reload()

static func _steps(words: String, now: int, most: int, pick: Callable) -> Control:
	var list: Array = range(1, most + 1).map(func(n: int) -> Dictionary: return {"id": str(n), "name": str(n)})
	return Kit.row([Cards.skip(Kit.text(Kit.t(words), 14, Look.TEXT_DIM)), Switch.of(list, str(now), pick, 34.0)], 8)

static func fill(p: PanelBase) -> void:
	var asked := _asked(p)
	if asked.is_empty():
		asked = await _first(p)
		if asked.is_empty():
			return
		_last = asked
	var kind: String = asked.keys()[0]
	var goods: Array = Game.defs.goods.map(func(g: Dictionary) -> Array: return [str(g.id), Poster.capital(I18n.pick(g.name))])
	goods.sort_custom(func(a: Array, b: Array) -> bool: return a[1].naturalnocasecmp_to(b[1]) < 0)
	var pick := OptionButton.new()
	for g: Array in goods:
		pick.add_item(g[1])
	pick.select(goods.find_custom(func(g: Array) -> bool: return kind == "good" and g[0] == str(asked.good)))
	if kind != "good":
		pick.text = Kit.t("goods.chain.pick")
	pick.item_selected.connect(func(i: int) -> void: to(p, {"good": goods[i][0]}))
	var turn := func(up: int, down: int) -> void:
		_up = up
		_down = down
		to(p, asked.duplicate())
	var top := Kit.flow([Cards.skip(pick), _steps("goods.chain.up", _up, 3, func(n: String) -> void: turn.call(int(n), _down)), _steps("goods.chain.down", _down, 4, func(n: String) -> void: turn.call(_up, int(n)))], 24)
	p.add(top)
	var d: Variant = await p.get_data("economy.chain", asked.merged({"up": _up, "down": _down}))
	if d == null:
		return
	p._take(d)
	GoodsPage.usual = float(d.usual)
	var heart: Dictionary = d.nodes.filter(func(n: Dictionary) -> bool: return int(n.col) == 0)[0]
	if kind == "good":
		top.add_child(Cards.skip(Kit.button(Kit.t("goods.open"), GoodsPage.open_good.bind(p, str(asked.good)))))
		top.add_child(Cards.skip(Kit.button(Kit.t("ui.on_map"), func() -> void: Game.show_layer("flow_good", {"good": str(asked.good)}))))
	else:
		top.add_child(p._go("firms" if kind == "firm" else "industry", kind, str(asked[kind]), Poster.capital(str(heart.name)), str(asked[kind]) if kind == "firm" else "industry.output/" + str(asked[kind])))
	p.section(Kit.t("goods.chain.title." + kind, {"name": str(heart.name)}))
	_told(p, d, heart)
	p.add(Export.coin(_web(p, d, heart), p._money))
	p.add(Poster.note(Kit.t("goods.chain.about", {"name": str(heart.name)})))

static func _told(p: PanelBase, d: Dictionary, heart: Dictionary) -> void:
	var of := {}
	for n: Dictionary in d.nodes:
		of[n.key] = n
	var say := func(list: Array) -> String: return ", ".join(list.map(func(x: Array) -> String: return "%s (%s)" % x))
	var lines: Array = []
	if heart.kind == "good":
		var change := float(heart.price_change)
		if float(heart.shortage) > SHORT:
			lines.append([Kit.t("goods.told.short", {"name": heart.name, "n": I18n.percent(heart.shortage, 0)}), Look.fill(Look.RED)])
		var carried: Array = d.links.filter(func(l: Dictionary) -> bool: return l.from == heart.key and absf(float(l.push)) >= PASSED and of[l.to].kind == "good")
		carried.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return absf(float(a.push)) > absf(float(b.push)))
		if absf(change) >= 0.01:
			var words := Kit.t("goods.told.dearer" if change > 0.0 else "goods.told.cheaper", {"name": heart.name, "n": I18n.percent(absf(change), 0), "months": int(d.rise_months) if d.rise_months != null else 0}) if d.rise_months != null else Kit.t("goods.told.since", {"name": heart.name, "n": GoodsPage.by(change)})
			if not carried.is_empty():
				words += " " + Kit.t("goods.told.passes", {"list": say.call(carried.slice(0, 4).map(func(l: Dictionary) -> Array: return [of[l.to].name, GoodsPage.by(float(l.push))]))})
			lines.append([words, Look.TEXT])
	var hangs: Array = d.nodes.filter(func(n: Dictionary) -> bool: return int(n.col) > 0 and n.kind == "good")
	hangs.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.owes) > float(b.owes))
	if not hangs.is_empty():
		lines.append([Kit.t("goods.told.hangs." + str(heart.kind), {"name": heart.name, "list": say.call(hangs.slice(0, 5).map(func(n: Dictionary) -> Array: return [n.name, I18n.percent(n.owes, 0 if float(n.owes) >= 0.1 else 1)]))}), Look.TEXT])
	var shelves: Array = d.nodes.filter(func(n: Dictionary) -> bool: return n.kind == "shelf" and float(n.owes) >= PASSED)
	shelves.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.owes) > float(b.owes))
	if not shelves.is_empty():
		lines.append([Kit.t("goods.told.shelves", {"list": say.call(shelves.slice(0, 3).map(func(n: Dictionary) -> Array: return [n.name, I18n.percent(n.owes, 1)]))}), Look.TEXT])
	for x: Array in lines:
		p.add(Cards.skip(Kit.para(Poster.capital(x[0]), 17, x[1])))

static func _web(p: PanelBase, d: Dictionary, heart: Dictionary) -> Loom:
	var nodes: Array = []
	var ties: Array = []
	var of := {}
	var low := 0
	var high := 0
	for n: Dictionary in d.nodes:
		if n.kind == "shelf" and float(n.owes) < PASSED:
			continue
		of[n.key] = n
		low = mini(low, int(n.col))
		high = maxi(high, int(n.col))
		nodes.append(_node(p, n, heart))
	for l: Dictionary in d.links:
		if not of.has(l.to):
			continue
		var from: Dictionary = of[l.from]
		var push := float(l.push)
		var ahead: float = push if from.kind != "good" or float(from.price_change) > GoodsPage.usual or push < 0.0 else 0.0
		var tone := Look.TEXT_DIM
		if float(from.get("shortage", 0.0)) > 0.02 or ahead >= PASSED:
			tone = Look.fill(Look.RED)
		elif ahead <= -PASSED:
			tone = Look.GREEN
		elif from.kind == "nation":
			tone = Look.TEXT
		var cost := float(l.cost)
		var used := float(l.used)
		var part := I18n.percent(cost, 0 if cost >= 0.1 else 1)
		var whole: String = Kit.t("goods.link.shelf" if of[l.to].kind == "shelf" else "goods.link.state" if from.kind == "nation" else "goods.link.made" if from.kind != "good" else "goods.link", {"value": p._cash(l.value), "cost": part, "used": I18n.percent(used, 0 if used >= 0.1 else 1)})
		if absf(push) >= PASSED:
			whole += ", " + Kit.t("goods.link.push", {"n": GoodsPage.by(push)})
		ties.append({"from": l.from, "to": l.to, "a": clampf(used if from.kind != "nation" else cost, 0.0, 1.0) * TALL, "b": clampf(cost, 0.0, 1.0) * TALL, "value": float(l.value), "faint": cost < 0.01 and used < 0.2 and absf(ahead) < PASSED, "tone": tone, "words": part + (" (%s)" % GoodsPage.by(push) if absf(push) >= PASSED else ""), "full": whole})
	nodes.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.order) > float(b.order))
	var heads := {0: Kit.t("goods.chain.here")}
	for k in range(low, high + 1):
		if k < 0:
			heads[k] = Kit.t("goods.chain.before" if k == -1 else "goods.chain.before.more", {"n": -k})
		elif k > 0:
			heads[k] = Kit.t("goods.chain.after" if k == 1 else "goods.chain.after.more", {"n": k})
	if d.nodes.any(func(n: Dictionary) -> bool: return n.kind == "shelf"):
		heads[high] = Kit.t("goods.chain.shelf")
	return Loom.of(nodes, ties, heads, 230.0)

static func _node(p: PanelBase, n: Dictionary, heart: Dictionary) -> Dictionary:
	var id := str(n.id)
	var first: bool = n.key == heart.key
	var tone := Look.TEXT if first else Look.TEXT_DIM
	var lines: Array = []
	var head: Control
	var topic := ""
	var hot := false
	match str(n.kind):
		"good":
			topic = "good.price/" + id
			hot = float(n.shortage) > SHORT
			if first:
				head = Kit.para(Poster.capital(str(n.name)), 18, Look.TEXT, Look.ui_bold)
				lines.append(GoodsPage.worth(p._cash(n.value)))
			else:
				head = Kit.link(Poster.capital(str(n.name)), to.bind(p, {"good": id}), 15)
				Cards.attach(head, topic)
			lines.append(GoodsPage.state_of(float(n.price_change), float(n.shortage)))
			if not first:
				lines.append(GoodsPage.small(Kit.t("goods.owes" if int(n.col) > 0 else "goods.owed", {"n": I18n.percent(n.owes, 0 if float(n.owes) >= 0.1 else 1), "name": heart.name}), Look.TEXT))
			if float(n.import_share) > 0.1:
				lines.append(GoodsPage.small(Kit.t("goods.from_abroad", {"n": I18n.percent(n.import_share, 0)})))
		"industry", "firm":
			topic = "industry.output/" + id if n.kind == "industry" else id
			tone = Book.ink("economy")
			head = Kit.para(Poster.capital(str(n.name)), 18, Look.TEXT, Look.ui_bold)
			lines.append(GoodsPage.worth(p._cash(n.value)))
			if n.has("industry_name"):
				lines.append(GoodsPage.trade_name(p, str(n.industry), str(n.industry_name)))
			hot = float(n.supplied) < 0.95
			lines.append(GoodsPage.small(Kit.t("goods.supplied", {"n": I18n.percent(n.supplied, 0)}), Look.fill(Look.RED) if hot else Look.TEXT_DIM))
		"nation":
			topic = "good.from/%s:%d" % [heart.id, p._number(n)]
			tone = Look.TEXT
			head = GoodsPage.nation(p, n)
			lines.append(GoodsPage.small(Kit.t("goods.part.all", {"n": I18n.percent(n.owes, 0)})))
			lines.append(GoodsPage.small(GoodsPage.way_name(n.way) + (", " + str(n.way.at.name) if n.way.has("at") else "")))
			hot = n.way.get("closed", false)
		"shelf":
			topic = "inflation"
			tone = Book.ink("economy")
			if n.trail != null:
				var trail := str(n.trail)
				head = Kit.link(Poster.capital(str(n.name)), func() -> void: Game.open_panel.emit("chronicle", {"tab": "why", "figure": trail, "subject": "country:%d" % Game.me()}), 15)
				Cards.attach(head, topic)
			else:
				head = GoodsPage.plain(Poster.capital(str(n.name)))
			lines.append(GoodsPage.small(Kit.t("goods.owes", {"n": I18n.percent(n.owes, 1), "name": heart.name}), Look.TEXT))
			lines.append(GoodsPage.small(Kit.t("goods.basket", {"n": I18n.percent(n.basket, 0)})))
			if n.inflation != null:
				lines.append(GoodsPage.small(Kit.t("goods.adds", {"n": ("+" if float(n.inflation) > 0.0 else "") + I18n.num(float(n.inflation) * 100.0, 1)}), GoodsPage.hue(float(n.inflation) * 4.0)))
	var b := Loom.block([MarketPage.whole(head)] + lines, Look.fill(Look.RED), hot)
	b.custom_minimum_size.y = TALL
	Cards.attach(b, topic)
	return {"key": n.key, "col": int(n.col), "name": Poster.capital(str(n.name)), "body": b, "tone": tone, "order": float(n.owes) * (1.0 if n.kind != "nation" else 0.001)}
