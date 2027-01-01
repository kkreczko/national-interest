class_name Views
extends RefCounted

const TALL := 4
const SHARES := ["percent", "percent0", "rate", "signed", "opinion", "index"]
const SIGNS := {"person": "man", "firm": "factory", "region": "pin", "country": "globe", "party": "banner", "media": "speech"}
const ROOMS := {"person": "state", "party": "state", "media": "society", "firm": "economy", "region": "world", "country": "world"}
const ROWS := 40

static func room(panel: String, tab := "") -> Color:
	var at := Book.find(panel, tab)
	return Book.ink(at[0].id) if not at.is_empty() else Look.TEXT

static func follow(t: Dictionary) -> void:
	match str(t.kind):
		"figure":
			if Feed.own(t) and t.get("topic") != null and not t.has("from"):
				Game.open_panel.emit("chronicle", {"tab": "history", "figure": str(t.topic)})
			elif not Feed.own(t):
				Game.open_panel.emit("entity", {"id": str(t.subject)})
			else:
				Game.open_panel.emit(str(t.from.panel), {"tab": str(t.from.tab)})
		"series":
			Game.open_panel.emit("chronicle", {"tab": "beside", "figure": str(t.figure), "group": str(t.get("group", ""))})
		"page":
			Pages.show("%s/%s" % [t.panel, t.tab], t.get("view", {}))
			var a: Dictionary = t.get("args", {}).duplicate()
			if str(t.tab) != "":
				a.tab = str(t.tab)
			Game.open_panel.emit(str(t.panel), a)
		"news", "event":
			Game.open_panel.emit("chronicle", {"tab": "events"})
		"entity":
			Game.open_panel.emit("entity", {"id": str(t.entity)})

static func dress(t: Tile) -> void:
	var s := t.spec
	match str(s.kind):
		"page":
			t.ink = room(str(s.panel), str(s.tab))
			t.say(str(s.get("called", "")))
		"map":
			t.ink = Look.TEXT
			t.say(Kit.t("wall.map.of", {"name": _layer(s)}))
		"news", "event":
			t.ink = Book.ink("record")
			t.say(Kit.t("wall.news." + str(s.get("about", "all"))) if s.kind == "news" else "")
		"series":
			t.ink = Book.ink("record")
			t.say(Published.title(str(s.figure)))
		"entity":
			t.ink = Book.ink(ROOMS.get(str(s.entity).get_slice(":", 0), "state"))
	t.set_slim(s.kind == "news" and t.size.y < Pack.ROW * 1.5)

static func empty(words := "wall.nothing") -> Control:
	return Poster.note(Kit.t(words))

static func fill(t: Tile, f: Feed) -> void:
	match str(t.spec.kind):
		"figure": await _figure(t, f)
		"series": _series(t, f)
		"news": _news(t, f)
		"event": _event(t, f)
		"entity": await _entity(t)
		"map": await _map(t)

static func _layer(s: Dictionary) -> String:
	var l := str(s.layer)
	var name := Kit.t("climate.layer." + l.trim_prefix("climate_") if l.begins_with("climate_") else "layer." + l)
	var good: Variant = s.get("args", {}).get("good")
	if good != null:
		for g: Dictionary in Game.defs.goods:
			if g.id == good:
				return "%s: %s" % [name, I18n.pick(g.name)]
	return name

static func _figure(t: Tile, f: Feed) -> void:
	var s := t.spec
	var topic := str(s.topic)
	var name := ""
	var unit := ""
	var good := 0.0
	var start := 0
	var values: Array = []
	var say := Callable()
	if f.told.has(topic) and Feed.own(s):
		var k: Dictionary = f.kept[topic]
		var x: Dictionary = f.told[topic]
		name = str(k.name)
		unit = str(k.unit)
		good = float(k.get("good", 0))
		start = x.start
		values = x.values
		say = x.say
		t.ink = room(str(k.panel))
	else:
		var d := await Cards.fetch(topic, str(s.subject) if str(s.get("subject", "")) != "" else "country:%d" % Game.me())
		if not is_instance_valid(t):
			return
		if d.has("error"):
			t.say(topic)
			t.put(Poster.note(I18n.error(str(d.error))))
			return
		name = str(d.name)
		if not Feed.own(s):
			name += ": " + str(d.get("subject_name", ""))
		unit = str(d.unit)
		good = float(d.get("good", 0))
		var money: Dictionary = d.get("money", {})
		say = func(v: float) -> String: return CardBody.show(v, unit, money)
		var v: Dictionary = d.get("value", {})
		values = v.get("series", [])
		start = Game.date() - values.size()
		if values.is_empty() and v.has("now"):
			values = [v.now]
		elif values.is_empty():
			t.say(Poster.capital(name))
			t.put(Kit.para(str(v.text), 18, Look.TEXT, Look.ui_bold) if v.has("text") else empty("wall.unknown"))
			return
		if d.has("panel"):
			t.ink = room(str(d.panel.id), str(d.panel.get("tab", "")))
	var known: Array = values.filter(func(v: Variant) -> bool: return v != null)
	if known.is_empty():
		t.say(Poster.capital(name))
		t.put(empty("ui.first_month"))
		return
	var now: String = CardBody.show(float(known.back()), unit, {}) if unit in OfficePage.SHARES else say.call(float(known.back()))
	var subject := str(s.get("subject", ""))
	var line := Lines.of([{"values": values, "tone": t.ink, "main": true, "mute": true}], start, say, false, 180.0 if _tall(t) else 60.0)
	Cards.attach(line, topic, subject)
	if _tall(t):
		t.say(Poster.capital(name), now)
		t.put(line if known.size() > 1 else empty("ui.first_month"))
		return
	t.say(Poster.capital(name))
	var side := Kit.col(-2)
	side.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	side.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	side.add_child(Kit.text(now, 32, Look.TEXT, Look.hero))
	side.add_child(_change(values, start, unit, good))
	Cards.attach(side, topic, subject)
	var row := Kit.row([side], 18)
	row.set_meta("elastic", true)
	if known.size() > 1:
		line.custom_minimum_size = Vector2(60, 40)
		line.size_flags_vertical = Control.SIZE_EXPAND_FILL
		row.add_child(line)
	t.put(row)

static func _tall(t: Tile) -> bool:
	return t.size.y > Pack.ROW * 2.5

static func _change(values: Array, start: int, unit: String, good: float) -> Control:
	var from := maxi(values.size() - 13, 0)
	while from < values.size() - 1 and values[from] == null:
		from += 1
	if from >= values.size() - 1 or values.back() == null:
		return Kit.text(Kit.t("ui.first_month"), 13, Look.TEXT_DIM)
	var was := float(values[from])
	var now := float(values.back())
	var share := unit in SHARES
	if not share and (was <= 0.0 or now <= 0.0):
		return Kit.text(I18n.date(start + from), 13, Look.TEXT_DIM)
	var d := (now - was) * 100.0 if share else now / was - 1.0
	var least := 0.05 if share else 0.0005
	var words := Kit.t("wall.change.none") if absf(d) < least else Kit.t("wall.change.points" if share else "wall.change", {"n": Kit.signed(d, false) if share else ("+" if d > 0.0 else "−") + I18n.percent(absf(d), 1), "m": values.size() - 1 - from})
	return Kit.text(words, 13, Look.TEXT_DIM if absf(d) < least or good == 0.0 else Look.GREEN if signf(d) == signf(good) else Look.RED)

static func _series(t: Tile, f: Feed) -> void:
	var s := t.spec
	var k := str(s.figure)
	var shape := str(s.get("shape", "lines"))
	var world: Dictionary = f.courses.get("%s/%s" % [k, "all" if shape == "ranking" else "few"], {})
	var me := Game.me()
	var ours: Array = world.get(me, [])
	t.say(Published.title(k), Published.say(k, float(ours.back())) if not ours.is_empty() and shape in ["lines", "each"] else "")
	if ours.size() < 2:
		t.put(empty("ui.first_month.note"))
		return
	var say := func(v: float) -> String: return Published.say(k, v)
	var all: Array = [{"id": me, "values": ours}]
	for id: int in f.states(s):
		if world.has(id) and world[id].size() == ours.size():
			all.append({"id": id, "values": world[id]})
	var by := func(a: Dictionary, b: Dictionary) -> bool: return a.values.back() > b.values.back()
	match shape:
		"ranking":
			all.sort_custom(by)
			t.put(_ranking(all, world, f.start, say))
		"slope":
			all.sort_custom(by)
			t.put(Slope.of(all.map(func(x: Dictionary) -> Dictionary: return {"name": Game.country_name(x.id), "from": x.values.front(), "to": x.values.back(), "main": x.id == me, "tone": Look.TEXT if x.id == me else Look.TEXT_DIM}), [Poster.capital(I18n.date(f.start)), Poster.capital(I18n.date(f.start + ours.size() - 1))], say))
		_:
			if shape == "each" or all.size() > 4:
				t.put(_each(all, f.start, say, k != "debt", t.field.size.x))
			else:
				var lines: Array = []
				for i in range(all.size() - 1, -1, -1):
					lines.append({"values": all[i].values, "tone": Color(Looks.SERIES[i]), "main": i == 0, "name": Game.country_name(all[i].id)})
				t.put(Lines.of(lines, f.start, say, k != "debt", 200.0))

static func _ranking(all: Array, world: Dictionary, start: int, say: Callable) -> Control:
	var long: int = all[0].values.size()
	var list: Array = world.values().filter(func(v: Array) -> bool: return v.size() == long)
	var places := {}
	for x: Dictionary in all:
		places[x.id] = []
	for m in long:
		var column := PackedFloat64Array(list.map(func(v: Array) -> float: return v[m]))
		column.sort()
		for x: Dictionary in all:
			places[x.id].append(column.size() - column.bsearch(x.values[m], false) + 1)
	return Ranking.of(all.map(func(x: Dictionary) -> Dictionary: return {"name": Game.country_name(x.id), "values": x.values, "places": places[x.id], "main": x.id == Game.me()}), start, say)

static func _each(all: Array, start: int, say: Callable, zero: bool, wide: float) -> Control:
	var low := INF
	var high := -INF
	for x: Dictionary in all:
		low = minf(low, x.values.min())
		high = maxf(high, x.values.max())
	var g := GridContainer.new()
	g.columns = clampi(int(wide / 210.0), 1, 6)
	g.add_theme_constant_override("h_separation", 22)
	g.add_theme_constant_override("v_separation", 10)
	for x: Dictionary in all.slice(1):
		var one := Kit.col(0)
		one.custom_minimum_size.x = 150
		one.add_child(Kit.row([Panels.swatch(x.id, 18), Kit.fixed(Kit.wide(Kit.text(Game.country_name(x.id), 14, Look.TEXT, Look.ui_medium)), 40.0), Kit.text(say.call(float(x.values.back())), 15, Look.TEXT, Look.ui_bold)], 7))
		var chart := Lines.of([{"values": all[0].values, "tone": Look.TEXT_DIM.darkened(0.35), "mute": true, "name": Game.country_name(all[0].id)}, {"values": x.values, "tone": Look.TEXT, "main": true, "mute": true, "name": Game.country_name(x.id)}], start, say, zero, 56.0)
		chart.within(low, high)
		one.add_child(chart)
		g.add_child(one)
	return g

static func picked(t: Dictionary, f: Feed) -> Array:
	var list: Array = f.ours if bool(t.get("own", true)) else f.events
	var about := str(t.get("about", "all"))
	if about != "all":
		var roots: Array = Walls.made().news[about]
		list = list.filter(func(e: Dictionary) -> bool: return str(e.key).get_slice(".", 0).get_slice("_", 0) in roots)
	var out := list.duplicate()
	var rank := func(e: Dictionary) -> int: return ["own", "enemy", "ally", "neighbour", "world"].find(str(e.get("near", "world"))) if str(e.get("near", "world")) in ["own", "world"] else 1
	out.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.date > b.date if a.date != b.date else rank.call(a) < rank.call(b) if rank.call(a) != rank.call(b) else a.importance > b.importance)
	return out.slice(0, ROWS)

static func _news(t: Tile, f: Feed) -> void:
	var list := picked(t.spec, f)
	if list.is_empty():
		t.put(empty("shell.record.quiet"))
		return
	if t.slim:
		t.put(Tape.of(list))
		return
	var c := Kit.col(7)
	var month := -1
	for e: Dictionary in list:
		if int(e.date) != month:
			month = int(e.date)
			c.add_child(Kit.text(Poster.capital(I18n.date(month)), 13, Look.TEXT_DIM))
		var great: bool = float(e.importance) >= 60.0
		var words := Kit.para(RecordPage.brief(e), 15, Look.TEXT, Look.ui_bold if great else Look.ui_medium)
		words.tooltip_text = "" if str(e.body).begins_with("event.") else str(e.body)
		words.mouse_filter = Control.MOUSE_FILTER_PASS
		var spec := {"kind": "event", "event": int(e.id), "date": int(e.date), "key": str(e.key), "title": str(e.title), "body": "" if str(e.body).begins_with("event.") else str(e.body)}
		var r := Kit.row([Poster.hold(Poster.top(Sign.of(RecordPage.sign_for(str(e.key)), 18.0, Look.TEXT if great else Look.TEXT_DIM)), 24), Kit.wide(words)], 8)
		r.set_meta("pin", spec)
		c.add_child(r)
	t.put(c)

static func _event(t: Tile, f: Feed) -> void:
	var e: Dictionary = f.asked.get(int(t.spec.event), t.spec)
	t.say(Poster.capital(I18n.date(int(e.date))))
	var c := Kit.col(3)
	c.add_child(Kit.para(str(e.title), 18, Look.TEXT, Look.ui_bold))
	if str(e.get("body", "")) != "" and not str(e.body).begins_with("event."):
		c.add_child(Kit.para(str(e.body), 15, Look.TEXT_DIM))
	t.put(Kit.row([Poster.hold(Poster.top(Sign.of(RecordPage.sign_for(str(e.key)), 32.0, t.ink)), 40), Kit.wide(c)], 12))

static func _entity(t: Tile) -> void:
	var id := str(t.spec.entity)
	var kind := id.get_slice(":", 0)
	var d := await Cards.fetch(id, id)
	if not is_instance_valid(t):
		return
	if d.has("error"):
		t.put(Poster.note(I18n.error(str(d.error))))
		return
	t.say(Poster.capital(str(d.name)))
	var mark: Control
	match kind:
		"person":
			var r: Dictionary = await Net.ask("people.person", {"person": id})
			if not is_instance_valid(t):
				return
			mark = Posts.token(r.result, 72.0) if r.ok else Sign.of("man", 48.0, t.ink)
		"country":
			mark = Panels.swatch(int(id.get_slice(":", 1)), 64)
		_:
			mark = Sign.of(SIGNS.get(kind, "paper"), 44.0, t.ink)
	mark.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	var c := Kit.col(6)
	if str(d.get("about", "")) != "":
		c.add_child(Kit.para(Cards.plain(str(d.about)), 15, Look.TEXT, Look.ui_medium))
	var money: Dictionary = d.get("money", {})
	var g := GridContainer.new()
	g.columns = 2 if t.field.size.x > 640.0 else 1
	g.add_theme_constant_override("h_separation", 28)
	g.add_theme_constant_override("v_separation", 2)
	g.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for x: Dictionary in d.get("facts", []):
		var words := str(x.text) if x.has("text") else CardBody.show(float(x.value), str(x.get("unit", "")), money)
		var name := Kit.para(Poster.capital(str(x.name)), 15, Look.TEXT_DIM)
		var value := Kit.number(words, Look.TEXT, 15)
		var r := Kit.row([name, value], 10)
		if x.has("topic"):
			Cards.attach(r, str(x.topic), id)
		g.add_child(r)
	c.add_child(g)
	t.put(Kit.row([mark, Kit.wide(c)], 16))

static func _map(t: Tile) -> void:
	var from := Plate.source(t)
	if from == null:
		var note := empty("wall.map.waits")
		var again := Timer.new()
		again.wait_time = 0.5
		again.one_shot = true
		again.autostart = true
		again.timeout.connect(func() -> void: _map(t))
		note.add_child(again)
		t.put(note)
		return
	var box := t.field.inner
	if box != null and box.has_meta("plate"):
		await box.get_meta("plate").layers.refresh()
		return
	var plate := Plate.of(from.store, str(t.spec.layer), t.spec.get("args", {}), str(t.spec.get("look", "near")))
	plate.size_flags_vertical = Control.SIZE_EXPAND_FILL
	var c := Kit.col(8)
	c.set_meta("elastic", true)
	c.set_meta("plate", plate)
	var legend := VBoxContainer.new()
	legend.add_theme_constant_override("separation", 4)
	c.add_child(plate)
	c.add_child(legend)
	plate.told.connect(func() -> void: Shell.legend_into(legend, plate.layers.legend(), true))
	t.put(c)
	await plate.layers.refresh()
