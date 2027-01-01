class_name RecordPage
extends RefCounted

const KINDS := {"politics": "ballot", "people": "man", "crisis": "siren", "climate": "storm", "conflict": "fire", "military": "soldier", "plague": "germ", "disease": "germ", "ills": "germ", "territory": "pin", "region": "pin", "market": "coins", "god": "bolt", "tech": "tube", "faith": "candle", "un": "globe", "trade": "ship", "state": "state", "fund": "coins", "war": "blast", "refuge": "refugee", "bank": "pillar", "bloc": "globe", "court": "case", "nuke": "bolt", "cabinet": "seat", "pact": "paper", "arms": "blast", "hospital": "bed", "upkeep": "tools", "border": "gate", "crossing": "gate", "prison": "bars", "currency": "coin", "project": "tools", "projects": "tools", "mission": "plane", "org": "globe", "blockade": "ship", "hunger": "bread", "crypto": "coin", "treaty": "paper", "care": "nurse", "housing": "house", "mortgage": "house", "peace": "hand", "rate": "coins", "peacekeepers": "shield", "protest": "banner", "riots": "fire", "uprising": "banner", "threat": "speech", "sanctions": "chain", "plants": "factory", "envoy": "case", "debt": "coins", "price": "price", "hyperinflation": "price", "tax": "stamp", "spending": "coins", "roads": "road", "strike": "blast", "campaign": "speech", "society": "people", "mobilization": "soldier", "exercise": "soldier", "ultimatum": "speech", "offer": "envelope", "aid": "hand", "relief": "hand", "bankruptcy": "price", "credit": "coins", "nationalized": "factory", "privatized": "factory"}
const METRICS := [["shell.record.rule", ["approval", "stability", "mood"]], ["shell.record.economy", ["growth", "inflation", "unemployment"]], ["shell.record.size", ["gdp_real", "population"]]]
const GOOD := {"approval": 1, "stability": 1, "mood": 1, "growth": 1, "inflation": -1, "unemployment": -1, "gdp_real": 1, "population": 0}
const MARKS := 7
const NOTED := 35.0

static func ink() -> Color:
	return Book.ink("record")

static func sign_for(key: String) -> String:
	return KINDS.get(key.get_slice(".", 0).get_slice("_", 0), "paper")

static func events(p: PanelBase) -> void:
	var own := CheckBox.new()
	own.text = Kit.t("ui.only_ours")
	own.button_pressed = p._own
	own.toggled.connect(func(on: bool) -> void:
		p._own = on
		p.reload())
	var level := OptionButton.new()
	for x: String in ["all", "important", "major"]:
		level.add_item(Poster.capital(Kit.t("ui.events." + x)))
	level.select([0.0, 35.0, 60.0].find(p._min))
	level.item_selected.connect(func(i: int) -> void:
		p._min = [0.0, 35.0, 60.0][i]
		p.reload())
	p.add(Kit.row([Kit.wide(Cards.skip(own)), Cards.skip(level)]))
	var list: Variant = await p.get_data("world.events", {"since": Game.date() - 60, "min": p._min, "country": Game.me() if p._own else null})
	if list == null:
		return
	if list.is_empty():
		p.add(Poster.note(Kit.t("shell.record.quiet")))
	told(p, list, 150)

static func told(p: PanelBase, list: Array, most: int) -> void:
	var months := {}
	for e: Dictionary in list:
		months.get_or_add(int(e.date), []).append(e)
	var dates := months.keys()
	dates.sort()
	dates.reverse()
	var shown := 0
	for month: int in dates:
		if shown >= most:
			return
		p.section(Poster.capital(I18n.date(month)))
		for one: Array in kinds(months[month]):
			p.add(_folded(one))
			shown += 1

static func kinds(month: Array) -> Array:
	var great := {}
	var small: Array = []
	for e: Dictionary in month:
		if float(e.importance) < NOTED:
			small.append(e)
		else:
			great.get_or_add(str(e.key), []).append(e)
	var out: Array = great.values()
	var heavy := func(a: Dictionary, b: Dictionary) -> bool: return float(a.importance) > float(b.importance)
	for one: Array in out:
		one.sort_custom(heavy)
	out.sort_custom(func(a: Array, b: Array) -> bool: return heavy.call(a[0], b[0]))
	small.sort_custom(heavy)
	if small.size() < 3:
		out.append_array(small.map(func(e: Dictionary) -> Array: return [e]))
	else:
		out.append(small)
	return out

static func _folded(one: Array) -> Control:
	if one.size() == 1:
		return _event(one[0])
	var small := float(one[0].importance) < NOTED
	var c := Kit.col(6)
	if not small:
		c.add_child(_event(one[0]))
	var rest: Array = one if small else one.slice(1)
	var under := Kit.col(8)
	var words := Kit.t("shell.record.minor" if small else "shell.record.alike", {"n": rest.size()})
	var b := Kit.link("▸ " + words, func() -> void: pass, 14)
	b.pressed.connect(func() -> void:
		if under.get_child_count() == 0:
			for e: Dictionary in rest:
				under.add_child(_event(e))
			b.text = "▾ " + words
		else:
			Kit.clear(under)
			b.text = "▸ " + words)
	c.add_child(Kit.row([Poster.hold(Kit.col(0), 34), Kit.wide(Cards.skip(b))], 12))
	c.add_child(under)
	return c

static func _event(e: Dictionary) -> Control:
	var great: bool = e.importance >= 60
	var c := Kit.col(1)
	c.add_child(Cards.skip(Kit.para(str(e.title), 18 if great else 16, Look.TEXT, Look.ui_bold if great else Look.ui_medium)))
	if str(e.body) != "" and not str(e.body).begins_with("event."):
		c.add_child(Cards.skip(Kit.para(str(e.body), 14, Look.TEXT_DIM)))
	var foot: Array = []
	if e.region != null:
		foot.append(Kit.entity("region:%d" % int(e.region), Game.region_name(int(e.region)), 14))
	if e.by_model:
		foot.append(Kit.link(Kit.t("minds.mark"), func() -> void: Game.open_panel.emit("minds", {"decision": int(e.decision)}), 13) if e.decision != null else Kit.text(Kit.t("minds.mark"), 13, Look.TEXT_DIM))
	if str(e.key) == "politics.task_given":
		foot.append(Cards.skip(Kit.link(Kit.t("ui.talks.open"), func() -> void: Game.open_panel.emit("cabinet", {"tab": "talks"}), 14)))
	if e.get("explained", false):
		foot.append(Cards.skip(CompendiumPage.door({"event": int(e.id)})))
	if not foot.is_empty():
		c.add_child(Kit.flow(foot, 14))
	var s := Sign.of(sign_for(str(e.key)), 30.0 if great else 22.0, ink() if great else Look.TEXT_DIM)
	var side := Poster.hold(Poster.top(s), 34)
	return Kit.row([side, Kit.wide(c)], 12)

static func _say(k: String, v: float) -> String:
	if k == "gdp_real":
		return I18n.money(v, Game.defs.countries[Game.me()].currency.code)
	if k == "population":
		return Poster.people(v)
	return I18n.percent(v, 1)

static func history(p: PanelBase) -> void:
	await OfficePage.figure(p)
	var all: Array = []
	for g: Array in METRICS:
		all.append_array(g[1])
	var h: Variant = await p.get_data("world.history", {"metrics": all})
	if h == null:
		return
	var list: Variant = await p.get_data("world.events", {"since": int(h.start), "min": 60.0, "country": Game.me()})
	if list == null:
		return
	var long := int(h.series.values().reduce(func(n: int, s: Array) -> int: return maxi(n, s.size()), 0))
	if long < 2:
		p.add(Poster.note(Kit.t("ui.first_month.note")))
		return
	var coin := float(Game.defs.countries[Game.me()].currency.per_usd)
	var top := _great(list, int(h.start), long)
	if not top.is_empty():
		p.add(Poster.note(Kit.t("shell.record.marks")))
	for g: Array in METRICS:
		p.section(Kit.t(g[0]))
		for k: String in g[1]:
			if h.series.has(k) and h.series[k].size() > 1:
				p.add(_chart(k, h.series[k].map(func(v: float) -> float: return v * coin) if k == "gdp_real" else h.series[k], int(h.start), top))
	if top.is_empty():
		return
	p.section(Kit.t("shell.record.great"))
	for e in top:
		p.add(Kit.row([Poster.hold(Poster.top(Sign.of(sign_for(str(e.key)), 22.0, ink())), 28), Kit.fixed(Cards.skip(Kit.text(I18n.date(int(e.date)), 14, Look.TEXT_DIM)), 128), Kit.wide(Cards.skip(Kit.para(str(e.title), 15)))], 10))

static func _great(list: Array, start: int, long: int) -> Array:
	var order: Array = list.duplicate()
	order.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.importance > b.importance if a.importance != b.importance else a.date > b.date)
	var out: Array = []
	var least := maxf(long / 24.0, 1.0)
	for e in order:
		if out.size() < MARKS and int(e.date) >= start and int(e.date) < start + long and not out.any(func(x: Dictionary) -> bool: return absf(x.date - e.date) < least):
			out.append(e)
	out.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.date < b.date)
	return out

static func _chart(k: String, values: Array, start: int, top: Array) -> Control:
	var c := Kit.col(3)
	var now := float(values.back())
	var first := float(values.front())
	var head := Kit.row([Kit.wide(Kit.text(Poster.capital(Kit.t("metric." + k)), 16, Look.TEXT, Look.ui_bold)), Kit.number(_say(k, now), Look.TEXT, 18)], 14)
	c.add_child(Cards.attach(head, k))
	var share: bool = not k in ["gdp_real", "population"]
	var d := (now - first) * 100.0 if share else now / maxf(first, 1e-9) - 1.0
	var least := 0.05 if share else 0.0005
	var words := Kit.t("shell.record.same") if absf(d) < least else Kit.t("shell.record.since.points" if share else "shell.record.since", {"n": Kit.signed(d, false) if share else ("+" if d > 0.0 else "−") + I18n.percent(absf(d), 1), "date": I18n.date(start)})
	c.add_child(Cards.skip(Kit.text(words, 14, Look.TEXT_DIM if absf(d) < least or GOOD[k] == 0 else Look.GREEN if signf(d) == GOOD[k] else Look.RED)))
	c.add_child(Cards.attach(Lines.of([{"values": values, "tone": ink(), "main": true, "mute": true}], start, func(v: float) -> String: return _say(k, v), false, 158.0, top.map(func(e: Dictionary) -> Dictionary: return {"date": int(e.date), "sign": sign_for(str(e.key))})), k))
	return c
