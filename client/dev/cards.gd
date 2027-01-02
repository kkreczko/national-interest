extends Node

const Watch := preload("res://dev/watch.gd")
const PANELS := ["decisions", "cabinet", "economy", "exchange", "budget", "interest", "society", "foreign", "military", "climate", "minds", "law", "powers", "people", "tech", "intel", "chronicle", "guide", "country", "region"]
const BATCH := 32
const DEEP := [["economy", {"tab": "goods", "good": "steel"}], ["economy", {"tab": "goods_chain", "good": "natural_gas"}], ["economy", {"tab": "goods_chain", "industry": "steelmaking"}], ["economy", {"tab": "industry", "industry": "steelmaking"}], ["economy", {"tab": "firms", "firm": ""}], ["exchange", {"tab": "companies", "firm": ""}], ["minds", {"panel": "settings", "tab": "minds"}], ["minds", {"panel": "settings", "tab": "models"}]]
var _wrong: Array[String] = []
var _seen := {}
var _number := RegEx.create_from_string("[−-]?[0-9][0-9\u00a0,]*(\\.[0-9]+)?")
var _date := RegEx.create_from_string("(\\p{L}+) ([0-9]{4})")
var _meaning := RegEx.create_from_string("[\\p{L}0-9]")
var _years := RegEx.create_from_string("^[0-9]{4}–[0-9]{4}$")
var _slow := 0.0
var _where := ""
var _raw := RegEx.create_from_string("[{}]|^[a-z_]+(\\.[a-z_0-9]+)+$|<null>")

func _ready() -> void:
	Watch.start()
	get_window().size = Vector2i(1600, 900)
	add_child(load("res://ui/ui.tscn").instantiate())
	Game.notice.connect(func(t: String, bad: bool) -> void:
		if bad:
			_fail("message: " + t))
	Game.defs_ready.connect(_run)
	Net.start_local()

func _fail(s: String) -> void:
	var line := "%s: %s" % [_where, s] if _where != "" else s
	if not line in _wrong:
		_wrong.append(line)

func _run() -> void:
	var setups := OS.get_environment("NI_CARDS") if OS.has_environment("NI_CARDS") else "POL:play,SWE:play,MNG:observer"
	for setup in setups.split(",", false):
		var iso := setup.get_slice(":", 0)
		I18n.lang = "en"
		I18n.changed.emit()
		var mode := setup.get_slice(":", 1) if setup.contains(":") else "play"
		if OS.has_environment("NI_SAVE"):
			await Watch.entered(await Game.load_game(OS.get_environment("NI_SAVE")))
		else:
			await Watch.entered(await Game.new_game({"mode": mode, "country": iso, "lang": "en", "turn_months": 1, "seed": 7, "name": "Cards"}))
		if mode != "play":
			for i in Game.defs.countries.size():
				if Game.defs.countries[i].iso3 == iso:
					Game.set_focus(i)
		if OS.has_environment("NI_MINDS"):
			var said: Dictionary = await Net.ask("minds.set", {"settings": JSON.parse_string(OS.get_environment("NI_MINDS"))})
			if not said.ok:
				_fail("minds.set: %s" % said.error)
		for i in int(OS.get_environment("NI_TURNS")) if OS.has_environment("NI_TURNS") else 1:
			await Watch.turn()
		await Watch.deeds()
		_seen = {}
		await _tour(iso)
		await _ask(iso, "en")
		await Net.ask("game.settings", {"lang": "pl"})
		await _ask(iso, "pl")
		await Net.ask("game.settings", {"lang": "en"})
	await _hands()
	_broken()
	for w in _wrong:
		print("WRONG ", w)
	print("cards checked, problems: %d, the slowest answer in a batch of %d: %.1f ms, the whole run: %.0f s" % [_wrong.size(), BATCH, _slow, Time.get_ticks_msec() / 1000.0])
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree(), _wrong.size())

func _tour(iso: String) -> void:
	await get_tree().create_timer(0.6).timeout
	_where = iso + " top"
	_walk(_figures())
	var names := OS.get_environment("NI_PANELS").split(",") if OS.has_environment("NI_PANELS") else PackedStringArray(PANELS)
	for name in names:
		var probe: PanelBase = load("res://ui/panels/%s.gd" % name).new()
		var all: Array = probe.tabs()
		probe.free()
		for t in all if not all.is_empty() else [""]:
			await _visit(iso, name, {"tab": t})
	for x in DEEP:
		if not names.has(x[0]):
			continue
		var a: Dictionary = x[1].duplicate()
		var page: String = a.get("panel", x[0])
		a.erase("panel")
		if a.has("firm"):
			var r: Dictionary = await Net.ask("economy.firms" if x[0] == "economy" else "market.screen", {"country": Game.me(), "limit": 1})
			if not r.ok or r.result.firms.is_empty():
				continue
			a.firm = str(r.result.firms[0].id) if str(r.result.firms[0].id).begins_with("firm:") else "firm:%s" % r.result.firms[0].id
		await _visit(iso, page, a)
	_where = ""

func _hud() -> Control:
	return get_tree().root.find_children("*", "Shell", true, false)[0]

func _figures() -> Control:
	return _hud()._strip._row if _hud() is Shell else _hud()._figures

func _visit(iso: String, name: String, a: Dictionary) -> void:
	_where = "%s %s/%s%s" % [iso, name, a.tab, "+" if a.size() > 1 else ""]
	Game.open_panel.emit(name, a)
	var panel: PanelBase = null
	for i in 200:
		await get_tree().process_frame
		panel = _opened(name)
		if i > 4 and panel != null and panel.body.get_child_count() > 0 and not panel.body.get_children().any(func(c: Node) -> bool: return c.has_meta("old")):
			break
	await get_tree().create_timer(0.25).timeout
	panel = _opened(name)
	_broken()
	if panel == null:
		_fail("no panel %s on screen" % name)
		return
	if name == "settings":
		await _settings(panel)
		return
	_walk(panel.body)
	_walk(_hud()._deeds)
	for b: Node in panel.find_children("*", "AskBox", true, false) + panel.find_children("*", "SpeechBox", true, false):
		var field: Control = b.get("_input")
		if b is AskBox:
			for k in ["prices", "approval", "debt"]:
				field.text = Kit.t("ask.example." + k)
				await b._ask()
				await _answered(panel, k, b._out)
		else:
			field.text = Kit.t("speech.placeholder")
			await b._read()
			await _answered(panel, "read", b._out)

func _settings(panel: PanelBase) -> void:
	_words(panel.body)
	for s: MindsSetup in panel.find_children("*", "MindsSetup", true, false):
		var place := _where
		for turned in _picks(s).size():
			for i in _picks(s)[turned].item_count:
				_where = "%s/choice %d.%d" % [place, turned, i]
				_pick(s, turned, i)
				await get_tree().create_timer(0.3).timeout
				if turned >= _picks(s).size() or _picks(s)[turned].selected != i:
					_fail("the choice does not stand")
				_words(panel.body)
				_broken()
		_where = place + "/wait"
		var last: int = _picks(s).size() - 1
		var had: Dictionary = (await Net.ask("minds.info")).result.settings
		for i in _picks(s)[last].item_count:
			_pick(s, last, i)
			await get_tree().process_frame
			await s._apply()
			var now: Dictionary = (await Net.ask("minds.info")).result.settings
			var want: String = "short" if i == 0 else "all" if i == _picks(s)[last].item_count - 1 else "some"
			if now.get("wait", "short") != want or (want == "some") != now.has("wait_seconds"):
				_fail("asked for %s, the game keeps %s for %s s" % [want, now.get("wait", "short"), now.get("wait_seconds")])
			await get_tree().process_frame
			if _picks(s)[last].selected != i:
				_fail("after Apply the list shows choice %d in place of %d" % [_picks(s)[last].selected, i])
		await Net.ask("minds.set", {"settings": had})
		_broken()
		_where = place

func _pick(s: MindsSetup, turned: int, i: int) -> void:
	var o: OptionButton = _picks(s)[turned]
	if i != o.selected:
		o.select(i)
		o.item_selected.emit(i)

func _words(n: Node) -> void:
	if n is Control and not n.visible:
		return
	var said: Array = range(n.item_count).map(func(i: int) -> String: return n.get_item_text(i)) if n is OptionButton else [n.text] if n is Label or n is Button else []
	for t: String in said:
		if _raw.search(t):
			_fail("unfinished text \"%s\"" % t.left(60))
	for c in n.get_children():
		_words(c)

func _opened(name: String) -> PanelBase:
	for p: PanelBase in get_tree().root.find_children("*", "PanelBase", true, false):
		if not p.is_queued_for_deletion() and p.get_script().resource_path.ends_with("/%s.gd" % name):
			return p
	return null

func _picks(s: MindsSetup) -> Array:
	return s.find_children("*", "OptionButton", true, false).filter(func(o: Node) -> bool: return not o.is_queued_for_deletion())

func _answered(panel: PanelBase, what: String, out: Control) -> void:
	await get_tree().process_frame
	_where += "/" + what
	if out.get_child_count() < 3:
		_fail("%s: no answer on screen" % _where)
	_broken()
	_walk(panel.body)
	_where = _where.trim_suffix("/" + what)

func _broken() -> void:
	for l in Watch.take():
		_fail("script error: " + l)

func _walk(n: Node) -> void:
	if n is Control and not n.visible or n.has_meta("card_skip"):
		return
	if n is Control and n.has_meta("card"):
		_note(n)
		for c in n.get_children():
			_inside(c)
		return
	if n is Label and n.text.strip_edges() != "" and not _plain(n.text):
		var heading: bool = n.get_theme_font("font") == Look.caps_bold or n.get_theme_font("font") == Look.serif_bold
		if _number.search(n.text) or n.autowrap_mode == TextServer.AUTOWRAP_OFF and not heading:
			_fail("no card for the text \"%s\"" % n.text.left(60))
	elif n is Bar or n is LineChart:
		_fail("no card for a %s next to \"%s\"" % ["bar" if n is Bar else "chart", _near(n)])
	elif n is Button and not n is OptionButton:
		_fail("no card for the button \"%s\"" % n.text)
	for c in n.get_children():
		_walk(c)

func _plain(s: String) -> bool:
	return not _meaning.search(_undated(s))

func _undated(s: String) -> String:
	for m in _date.search_all(s):
		if I18n.date(int(m.get_string(2)) * 12 + _month(m.get_string(1))) == m.get_string():
			s = s.replace(m.get_string(), "")
	return s

func _month(s: String) -> int:
	for i in 12:
		if I18n.date(i).get_slice(" ", 0) == s:
			return i
	return 0

func _inside(n: Node) -> void:
	if n.has_meta("card"):
		_note(n)
	for c in n.get_children():
		_inside(c)

func _near(n: Node) -> String:
	for x in n.get_parent().find_children("*", "Label", true, false):
		return x.text.left(40)
	return "?"

func _note(n: Control) -> void:
	var topic := str(n.get_meta("card"))
	var subject := Cards.subject_of(n)
	var key := topic + "|" + subject
	var shown := ""
	var many := n is VBoxContainer and n.get_child_count() > 0 and not n.get_child(0) is Label
	var labels: Array = [n] if n is Label else ([] if many else n.find_children("*", "Label", true, false))
	for l in labels:
		if l.get_theme_font("font") == Look.condensed_bold and _number.search(_undated(l.text)) and not _years.search(l.text):
			shown = l.text
			break
	if not _seen.has(key):
		_seen[key] = {"topic": topic, "subject": subject, "params": n.get_meta("card_params", {}), "where": _where, "shown": []}
	if shown != "" and not shown in _seen[key].shown:
		_seen[key].shown.append(shown)

func _value(s: String) -> Array:
	var m := _number.search(s)
	if m == null:
		return []
	var body := m.get_string().replace(",", "").replace("\u00a0", "")
	var minus := body.begins_with("−") or body.begins_with("-")
	body = body.lstrip("−-")
	var scale := 1e-6
	var word := false
	var named := s.substr(m.get_end()).strip_edges().get_slice(" ", 0)
	for u in [["unit.trillion", 1e6], ["unit.billion", 1e3], ["unit.million", 1.0], ["unit.thousand", 1e-3]]:
		if named == Kit.t(u[0]):
			scale = u[1]
			word = true
	var step := pow(10.0, -float(body.get_slice(".", 1).length() if body.contains(".") else 0)) * scale
	return [body.to_float() * scale * (-1.0 if minus else 1.0), step, word, scale]

func _fetch(q: Dictionary, box: Dictionary) -> void:
	var clock := Time.get_ticks_usec()
	box.answer = {"ok": true, "result": Cards.told[q.topic]} if Cards.told.has(q.topic) else await Net.ask("explain.card", q)
	_slow = maxf(_slow, (Time.get_ticks_usec() - clock) / 1000.0)

func _ask(iso: String, lang: String) -> void:
	_where = "%s %s" % [iso, lang]
	var todo: Array = _seen.values()
	var done := {}
	var at := 0
	while at < todo.size():
		var batch: Array = []
		while at < todo.size() and batch.size() < BATCH:
			var x: Dictionary = todo[at]
			at += 1
			var key: String = x.topic + "|" + x.subject
			if done.has(key):
				continue
			done[key] = true
			var q := {"topic": x.topic, "subject": x.subject}
			if not x.params.is_empty():
				q.params = x.params
			var box := {"of": x}
			batch.append(box)
			_fetch(q, box)
		while batch.any(func(b: Dictionary) -> bool: return not b.has("answer")):
			await get_tree().process_frame
		for b in batch:
			_judge(b.of, b.answer, lang, todo)
	print("%s %s: %d cards on screen, %d with links, %.0f s from the start" % [iso, lang, _seen.size(), done.size(), Time.get_ticks_msec() / 1000.0])
	_where = ""

func _judge(x: Dictionary, r: Dictionary, lang: String, todo: Array) -> void:
	var tag: String = "%s (%s)" % [x.topic, x.where]
	if not r.ok:
		_fail("%s: %s" % [tag, r.error])
		return
	_texts(tag, r.result)
	_sums(tag, r.result)
	if lang == "en":
		_same(tag, r.result, x.shown)
	var home := str(r.result.get("home", x.subject))
	for t in RichCard.topics(str(r.result.about)) + r.result.affects.map(func(a: Dictionary) -> String: return a.topic):
		todo.append({"topic": str(t), "subject": home, "params": {}, "where": "link in " + str(x.topic), "shown": []})
	for list in [r.result.parts, r.result.facts]:
		for p in list:
			if p.has("topic"):
				todo.append({"topic": str(p.topic), "subject": x.subject, "params": {}, "where": "part of " + str(x.topic), "shown": []})
	for l in r.result.levers:
		if l.has("topic"):
			todo.append({"topic": str(l.topic), "subject": home, "params": l.get("params", {}), "where": "lever in " + str(x.topic), "shown": []})

func _texts(tag: String, r: Dictionary) -> void:
	var all: Array = [r.name, r.about]
	for list in ["parts", "facts", "changes", "affects", "levers"]:
		for x in r[list]:
			for f in ["name", "text", "cause"]:
				if x.get(f) != null:
					all.append(x[f])
	for m in r.get("minds", []):
		all.append_array([m.name, m.text] if m.text != "" else [m.name])
	all.append_array(r.get("warnings", []))
	var key := RegEx.create_from_string("^#?[a-z_]+(\\.[a-z_0-9]+)+$")
	for s in all:
		if str(s).strip_edges() == "" or key.search(str(s)):
			_fail("%s: missing text %s" % [tag, s])
		if str(s).contains("{") and str(s).contains("}"):
			_fail("%s: unfilled text %s" % [tag, s])

func _sums(tag: String, r: Dictionary) -> void:
	if r.parts.is_empty():
		return
	var whole: float = float(r.total.value) if r.has("total") else float(r.value.get("now", 0.0))
	var sum := 0.0
	var size := 0.0
	for p in r.parts:
		sum += float(p.value)
		size += absf(float(p.value))
	if absf(sum - whole) > 0.01 * maxf(absf(whole), 1e-6):
		_fail("%s: parts give %f, the value is %f" % [tag, sum, whole])
	if absf(float(r.get("residual", 0.0))) > 0.25 * size:
		_fail("%s: unexplained %f of %f" % [tag, r.residual, whole])

func _same(tag: String, r: Dictionary, shown: Array) -> void:
	if not r.has("value") or r.value.get("now") == null:
		return
	var card := _value(CardBody.show(float(r.value.now), r.unit, r.money))
	for s: String in shown:
		if s.to_lower() == str(r.name).to_lower():
			continue
		var screen := _value(s)
		if screen.is_empty() or card.is_empty():
			continue
		if not _near_to(screen, card) and (screen[2] or not card[2] or not _near_to([screen[0] / screen[3] * card[3], screen[1] / screen[3] * card[3]], card)):
			_fail("%s: the screen says %s, the card %s" % [tag, s, CardBody.show(float(r.value.now), r.unit, r.money)])

func _near_to(a: Array, b: Array) -> bool:
	return absf(absf(a[0]) - absf(b[0])) <= 0.6 * (a[1] + b[1]) + 0.004 * absf(b[0]) + 1e-12

func _move(to: Vector2) -> void:
	var e := InputEventMouseMotion.new()
	e.position = to
	e.global_position = to
	get_viewport().push_input(e, true)

func _stay(seconds: float) -> void:
	await get_tree().create_timer(seconds).timeout

func _press(code: Key) -> void:
	for on in [true, false]:
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.pressed = on
		get_viewport().push_input(e, true)

func _spot(c: Control) -> Vector2:
	return c.get_global_rect().get_center()

func _glide(a: Vector2, b: Vector2) -> void:
	for i in 24:
		_move(a.lerp(b, i / 23.0))
		await _stay(0.016)

func _hands() -> void:
	if Game.mode() != "play" or not Game.has_game():
		await Watch.entered(await Game.new_game({"mode": "play", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": "Cards"}))
		await _stay(0.6)
	_where = "hands"
	Cards.delay = 0.15
	Cards.rest = true
	Game.open_panel.emit("cabinet", {"tab": "government"})
	await _stay(0.8)
	var figures: Array = _figures().get_children().filter(func(c: Node) -> bool: return c.has_meta("card"))
	var room := Rect2(Vector2.ZERO, get_viewport().get_visible_rect().size)
	for f in figures:
		_move(_spot(f))
		await _stay(0.45)
		if Cards.stack.size() != 1:
			_fail("no card over the figure %s" % f.get_meta("card"))
			continue
		var r: Rect2 = Cards.stack[0].get_global_rect()
		if not room.encloses(r) or r.has_point(_spot(f)):
			_fail("the card of %s is under the pointer or off screen: %s" % [f.get_meta("card"), r])
	var first: Control = figures[0]
	_move(_spot(first))
	await _stay(0.4)
	var card: CardView = Cards.stack[0] if not Cards.stack.is_empty() else null
	if card == null:
		return
	var a := _spot(first)
	var b := card.get_global_rect().position + Vector2(60, 20)
	for i in 12:
		_move(a.lerp(b, i / 11.0))
		await get_tree().process_frame
		if Cards.stack.is_empty() or Cards.stack[0] != card:
			_fail("the card flickers between the figure and the card")
			break
	await _stay(0.7)
	if Cards.stack.is_empty() or Cards.stack[0].pinned != 1:
		_fail("resting on a card does not frame it")
		return
	for level in range(1, 5):
		var at := _link(Cards.stack[-1])
		if at == Vector2.ZERO:
			_fail("no link in the card %s" % Cards.stack[-1].topic)
			break
		_move(at)
		await _stay(0.5)
		if Cards.stack.size() != level + 1:
			_fail("level %d did not open, open cards: %d" % [level, Cards.stack.size()])
			break
		var r: Rect2 = Cards.stack[-1].get_global_rect()
		if not room.encloses(r):
			_fail("level %d is off screen: %s" % [level, r])
		var opened: CardView = Cards.stack[-1]
		await _glide(at, r.position + Vector2(40, 16))
		if Cards.stack.size() != level + 1 or Cards.stack[-1] != opened:
			_fail("level %d closed on the way to it" % level)
			break
		await _stay(0.75)
	print("nested cards: ", Cards.stack.map(func(v: CardView) -> String: return v.topic))
	var deep := Cards.stack.size()
	_press(KEY_ESCAPE)
	await _stay(0.1)
	if Cards.stack.size() != deep - 1:
		_fail("Esc closed %d cards" % (deep - Cards.stack.size()))
	if not _hud().is_open():
		_fail("Esc on a card closed the panel too")
	_press(KEY_T)
	var kept := Cards.stack.duplicate()
	_move(Vector2(1500, 600))
	await _stay(0.9)
	if Cards.stack.slice(0, kept.size()) != kept:
		_fail("cards kept with T closed by themselves")
	while not Cards.stack.is_empty():
		_press(KEY_ESCAPE)
		await get_tree().process_frame
	_move(_spot(first))
	await _stay(0.5)
	var top: Vector2 = Cards.stack[0].get_global_rect().position + Vector2(60, 20) if not Cards.stack.is_empty() else Vector2.ZERO
	_move(top)
	await _stay(0.8)
	var link := _link(Cards.stack[0]) if not Cards.stack.is_empty() else Vector2.ZERO
	_move(link)
	await _stay(0.5)
	if Cards.stack.size() != 2:
		_fail("the nested card did not open for the second time")
	_move(top)
	await _stay(0.9)
	if Cards.stack.size() != 1:
		_fail("leaving a nested card left %d cards open" % Cards.stack.size())
	_move(Vector2(1500, 600))
	await _stay(0.6)
	if not Cards.stack.is_empty():
		_fail("the card stays after the pointer has left")
	var act: Control = null
	for x in _hud()._deeds.find_children("*", "Button", true, false):
		if str(x.get_meta("card", "")).begins_with("action.") and x.is_visible_in_tree() and room.has_point(_spot(x)):
			act = x
			break
	if act == null:
		_fail("no order stands in the block of actions")
	else:
		_move(_spot(act))
		await _stay(0.6)
		if Cards.stack.size() != 1:
			_fail("no card over the button " + act.text)
	Cards.close_all()
	_where = ""

func _link(v: CardView) -> Vector2:
	var area := v.get_global_rect()
	for r in v.find_children("*", "RichCard", true, false):
		for w in r.words:
			var p: Vector2 = r.global_position + w.rect.get_center()
			if w.topic != "" and area.has_point(p) and not Cards.stack.any(func(o: CardView) -> bool: return Cards.stack.find(o) > Cards.stack.find(v) and o.holds(p)):
				return p
	return Vector2.ZERO
