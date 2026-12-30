class_name OfficePage
extends RefCounted

const YEAR := 12
const MARKS := 7
const NEAREST := 10
const PUBLISHED := {"inflation": "inflation", "unemployment": "unemployment", "growth": "growth", "gdp_real": "gdp_real", "gdp_pc": "gdp_head", "bond_yield": "bond_yield", "gini": "gini", "health": "health", "education": "education", "crime": "crime", "trust": "trust", "debt_gdp": "debt"}
const SHOWN := 6
const SHARES := ["percent", "percent0", "rate"]
const COINS := ["money", "homes", "wage", "price"]
static var _figure := "balance_gdp"
static var _law := -1
static var _other := ""

static func ink() -> Color:
	return Book.ink("record")

static func _choice(p: PanelBase, list: Array, now: Variant, pick: Callable) -> OptionButton:
	var o := OptionButton.new()
	for x: Array in list:
		o.add_item(x[1])
		if x[0] == now:
			o.select(o.item_count - 1)
	o.item_selected.connect(func(i: int) -> void:
		pick.call(list[i][0])
		p.reload())
	return Cards.skip(o)

static func _kept(p: PanelBase) -> Dictionary:
	var list: Variant = await p.get_data("office.figures")
	var out := {}
	if list != null:
		for f: Dictionary in list:
			out[str(f.id)] = f
	return out

static func _series(p: PanelBase, topics: Array) -> Dictionary:
	var got: Variant = await p.get_data("office.series", {"topics": topics})
	return {} if got == null else got

static func _told(f: Dictionary, got: Dictionary) -> Dictionary:
	var s: Dictionary = got.series[f.id]
	var coin: bool = f.unit in COINS
	var per := float(got.money.per_unit) if coin else 1.0
	var values: Array = s.values.map(func(v: Variant) -> Variant: return null if v == null else float(v) * per)
	if f.unit in SHARES:
		var digits := _digits(values)
		return {"start": int(s.start), "values": values, "say": func(v: float) -> String: return I18n.percent(v, digits)}
	var plain: Dictionary = {"code": got.money.code, "per_unit": 1.0} if coin else got.money
	return {"start": int(s.start), "values": values, "say": func(v: float) -> String: return CardBody.show(v, f.unit, plain)}

static func _digits(values: Array) -> int:
	var known := values.filter(func(v: Variant) -> bool: return v != null)
	var room: float = 0.0 if known.is_empty() else (known.max() - known.min()) * 100.0
	return 0 if room >= 10.0 else 1 if room >= 1.0 or room <= 0.0 else mini(1 + ceili(-log(room) / log(10.0)), 3)

static func _panels(kept: Dictionary) -> Array:
	var out: Array = []
	for f: Dictionary in kept.values():
		if not f.panel in out:
			out.append(f.panel)
	out.sort_custom(func(a: String, b: String) -> bool: return _panel(a) < _panel(b))
	return out

static func _panel(k: String) -> String:
	return Kit.t("panel." + k) if I18n.has("panel." + k) else Kit.t("shell.office.other")

static func _named(list: Array) -> Array:
	var out := list.map(func(f: Dictionary) -> Array: return [f.id, Poster.capital(str(f.name))])
	out.sort_custom(func(a: Array, b: Array) -> bool: return a[1].naturalnocasecmp_to(b[1]) < 0)
	return out

static func figure(p: PanelBase) -> void:
	if p.args.get("figure") is String:
		_figure = p.args.figure
	p.args.erase("figure")
	var kept := await _kept(p)
	var live: Array = kept.values().filter(func(f: Dictionary) -> bool: return int(f.known) > 1 and f.moves)
	if live.is_empty():
		return
	var ids := live.map(func(f: Dictionary) -> String: return f.id)
	if not _figure in ids:
		_figure = "inflation" if "inflation" in ids else ids[0]
	var f: Dictionary = kept[_figure]
	var here := live.filter(func(x: Dictionary) -> bool: return x.panel == f.panel)
	p.section(Kit.t("shell.office.any"))
	p.add(Poster.note(Kit.t("shell.office.any_about", {"n": live.size()})))
	p.add(Kit.flow([_choice(p, _panels(kept).filter(func(k: String) -> bool: return live.any(func(x: Dictionary) -> bool: return x.panel == k)).map(func(k: String) -> Array: return [k, _panel(k)]), f.panel, func(k: String) -> void: _figure = _named(live.filter(func(x: Dictionary) -> bool: return x.panel == k))[0][0]), _choice(p, _named(here), _figure, func(k: String) -> void: _figure = k)], 10))
	var got := await _series(p, [_figure])
	var list: Variant = await p.get_data("world.events", {"since": int(f.from), "min": 60.0, "country": Game.me()})
	var laws: Variant = await p.get_data("office.laws")
	if got.is_empty() or list == null or laws == null:
		return
	var t := _told(f, got)
	var marks := _marks(list, laws, t.start, t.values.size())
	p.add(_chart(f, t, marks, 210.0))
	for m: Dictionary in marks:
		p.add(Kit.row([Poster.hold(Poster.top(Sign.of(m.sign, 20.0, ink())), 28), Kit.fixed(Cards.skip(Kit.text(I18n.date(m.date), 14, Look.TEXT_DIM)), 128), Kit.wide(Cards.skip(Kit.para(m.title, 15)))], 10))

static func _marks(list: Array, laws: Array, start: int, long: int) -> Array:
	var out: Array = laws.filter(func(l: Dictionary) -> bool: return _figure in l.figures and int(l.date) >= start).slice(0, MARKS).map(func(l: Dictionary) -> Dictionary: return {"date": int(l.date), "sign": "stamp", "title": str(l.title)})
	for e: Dictionary in RecordPage._great(list, start, long):
		if out.size() < MARKS and not out.any(func(m: Dictionary) -> bool: return m.date == int(e.date)):
			out.append({"date": int(e.date), "sign": RecordPage.sign_for(str(e.key)), "title": str(e.title)})
	out.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.date < b.date)
	return out

static func _chart(f: Dictionary, t: Dictionary, marks: Array, tall: float) -> Control:
	var c := Kit.col(3)
	var known: Array = range(t.values.size()).filter(func(i: int) -> bool: return t.values[i] != null)
	var top: int = known.reduce(func(a: int, i: int) -> int: return i if t.values[i] > t.values[a] else a, known[0])
	var low: int = known.reduce(func(a: int, i: int) -> int: return i if t.values[i] < t.values[a] else a, known[0])
	c.add_child(Cards.attach(Kit.row([Kit.wide(Kit.text(Poster.capital(str(f.name)), 16, Look.TEXT, Look.ui_bold)), Kit.number(t.say.call(t.values[known.back()]), Look.TEXT, 18)], 14), f.id))
	c.add_child(Cards.skip(Kit.para(Kit.t("shell.office.range", {"high": t.say.call(t.values[top]), "top": I18n.date(t.start + top), "low": t.say.call(t.values[low]), "bottom": I18n.date(t.start + low)}), 14, Look.TEXT_DIM)))
	var chart := Lines.of([{"values": t.values, "tone": ink(), "main": true, "mute": true}], t.start, t.say, false, tall, marks)
	chart.set_meta("called", Poster.capital(str(f.name)))
	c.add_child(Cards.attach(chart, f.id))
	return c

static func after(p: PanelBase) -> void:
	if p.args.has("law"):
		_law = int(p.args.law)
	p.args.erase("law")
	var kept := await _kept(p)
	var laws: Variant = await p.get_data("office.laws")
	if kept.is_empty() or laws == null:
		return
	var now := Game.date()
	var list: Array = laws.filter(func(l: Dictionary) -> bool: return int(l.date) < now)
	if list.is_empty():
		p.add(Poster.note(Kit.t("shell.after.none")))
		return
	if not list.any(func(l: Dictionary) -> bool: return int(l.id) == _law):
		var told := list.filter(func(l: Dictionary) -> bool: return not l.figures.is_empty())
		_law = int((told if not told.is_empty() else list)[0].id)
		_other = ""
	var law: Dictionary = list.filter(func(l: Dictionary) -> bool: return int(l.id) == _law)[0]
	var pick := _choice(p, list.map(func(l: Dictionary) -> Array: return [int(l.id), "%s · %s" % [I18n.date(int(l.date)), l.title]]), _law, func(k: int) -> void:
		_law = k
		_other = "")
	pick.fit_to_longest_item = false
	pick.clip_text = true
	pick.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	p.add(pick)
	p.section(str(law.title))
	var live := func(k: String) -> bool: return kept.has(k) and int(kept[k].known) > 1 and kept[k].moves
	var ours: Array = law.figures.filter(live)
	ours.sort_custom(func(a: String, b: String) -> bool: return PUBLISHED.has(a) and not PUBLISHED.has(b))
	ours = ours.slice(0, SHOWN)
	p.add(Poster.note(Kit.t("shell.after.about" if not ours.is_empty() else "shell.after.unknown", {"date": I18n.date(int(law.date))})))
	if _other != "" and live.call(_other) and not _other in ours:
		ours.push_front(_other)
	var spare: Array = [["", Kit.t("shell.after.also")]] + _named(kept.values().filter(func(f: Dictionary) -> bool: return live.call(f.id)))
	p.add(_choice(p, spare, _other, func(k: String) -> void: _other = k))
	if ours.is_empty():
		return
	var got := await _series(p, ours)
	var need := ours.filter(func(k: String) -> bool: return PUBLISHED.has(k)).map(func(k: String) -> String: return PUBLISHED[k])
	var world := {} if need.is_empty() else await Published.read(p, Published.states(), need)
	if got.is_empty():
		return
	var many := false
	for k: String in ours:
		many = _beside(p, kept[k], _told(kept[k], got), int(law.date), world) or many
	if many:
		p.add(Poster.note(Kit.t("shell.after.near", {"n": NEAREST})))
	p.add(Cards.skip(Kit.para(Kit.t("shell.after.cause"), 15)))

static func _beside(p: PanelBase, f: Dictionary, t: Dictionary, day: int, world: Dictionary) -> bool:
	var from := maxi(day - YEAR, t.start)
	var cut: Array = t.values.slice(from - t.start)
	var at := day - from
	if cut.size() < 2 or at < 0 or at >= cut.size() or cut[at] == null or cut.back() == null:
		return false
	var c := Kit.col(3)
	c.add_child(Cards.attach(Kit.row([Kit.wide(Kit.text(Poster.capital(str(f.name)), 16, Look.TEXT, Look.ui_bold)), Kit.number(t.say.call(cut.back()), Look.TEXT, 18)], 14), f.id))
	var words := Kit.t("shell.after.course" if cut[0] != null and at > 0 else "shell.after.since", {"first": t.say.call(cut[0]) if cut[0] != null else "", "then": t.say.call(cut[at]), "now": t.say.call(cut.back())})
	var lines: Array = [{"values": cut, "tone": ink(), "main": true, "mute": true, "name": Game.country_name(Game.me())}]
	var say: Callable = t.say
	var near: Array = []
	if PUBLISHED.has(f.id) and not world.is_empty() and at > 0:
		var k: String = PUBLISHED[f.id]
		near = _nearest(world, k, from, at)
		if not near.is_empty():
			var us: Array = near.pop_front().values
			var digits := _digits(near.reduce(func(all: Array, x: Dictionary) -> Array: return all + x.values, us))
			say = func(v: float) -> String: return I18n.percent(v, digits) if k in Published.WHOLE else Published.say(k, v)
			lines = near.map(func(x: Dictionary) -> Dictionary: return {"values": x.values, "tone": Look.TEXT_DIM.darkened(0.35), "mute": true, "name": Game.country_name(x.id)}) + [{"values": us, "tone": ink(), "main": true, "mute": true, "name": Game.country_name(Game.me())}]
			var step: float = us.back() - us[at]
			var under := near.filter(func(x: Dictionary) -> bool: return x.values.back() - x.values[at] < step).size()
			var over := near.filter(func(x: Dictionary) -> bool: return x.values.back() - x.values[at] > step).size()
			words += " " + Kit.t("shell.after.place", {"told": Published.compared(step, under, over, near.size())})
	c.add_child(Cards.skip(Kit.para(words, 14, Look.TEXT_DIM)))
	var chart := Lines.of(lines, from, say, false, 170.0, [{"date": day, "sign": "stamp"}])
	chart.set_meta("called", Poster.capital(str(f.name)))
	c.add_child(Cards.attach(chart, f.id))
	p.add(c)
	return not near.is_empty()

static func _nearest(world: Dictionary, k: String, from: int, at: int) -> Array:
	var cut := {}
	for id: int in world.series:
		var own := {}
		for m: String in world.series[id]:
			own[m] = world.series[id][m].slice(from - int(world.start))
		cut[id] = Published.values(own, k)
	var ours: Array = cut.get(Game.me(), [])
	if ours.size() < 2:
		return []
	var out: Array = []
	for id: int in cut:
		if id == Game.me() or cut[id].size() != ours.size():
			continue
		var apart := 0.0
		for i in at + 1:
			apart += (cut[id][i] - ours[i]) ** 2
		out.append({"id": id, "values": cut[id], "apart": apart})
	out.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.apart < b.apart)
	return [{"id": Game.me(), "values": ours}] + out.slice(0, NEAREST)
