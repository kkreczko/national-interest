class_name Did
extends VBoxContainer

static var opened := {}
static var _going := {}
static var _months := {}
var law := 0
var _facts := {}
var _body := Kit.col(10)
var _state := Kit.col(8)
var _run: Button

static func of(id: int) -> Did:
	var x := Did.new()
	x.law = id
	return x

static func key(id: int) -> String:
	return "%d:%d" % [Game.me(), id]

static func door(id: int, held: Container) -> Button:
	var b := Kit.link(Kit.t("did.hide" if opened.has(key(id)) else "did.title"), func() -> void: pass, 13)
	b.pressed.connect(func() -> void:
		var on := not opened.has(key(id))
		if on:
			opened[key(id)] = true
		else:
			opened.erase(key(id))
		b.text = Kit.t("did.hide" if on else "did.title")
		Kit.clear(held)
		if on:
			held.add_child(of(id)))
	return Cards.skip(b)

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	add_child(_body)
	Net.pushed.connect(_pushed)
	_fill()

func _exit_tree() -> void:
	Net.pushed.disconnect(_pushed)

func _fill() -> void:
	var r: Dictionary = await Net.ask("guide.did", {"law": law, "lang": I18n.lang})
	if not is_inside_tree():
		return
	Kit.clear(_body)
	if not r.ok:
		_body.add_child(Kit.para(I18n.error(str(r.error)), 15, Look.AMBER))
		return
	_facts = r.result
	if _facts.did != null:
		_result(_facts.did)
	else:
		_body.add_child(Cards.skip(Kit.para(Kit.t("did.about", {"copies": int(_facts.copies)}), 14, Look.TEXT_DIM)))
	if _facts.cannot != null:
		_body.add_child(Cards.skip(Kit.para(I18n.error(str(_facts.cannot)), 14, Look.AMBER)))
		return
	_offer()

func _offer() -> void:
	var list: Array = _facts.choices
	if not list.any(func(x: Dictionary) -> bool: return int(x.months) == int(_months.get(law, 0))):
		_months[law] = int(list.back().months)
	_run = Kit.button(Kit.t("did.measure" if _facts.did == null else "did.again"), _begin)
	_run.disabled = not Game.can_act()
	var line := Kit.flow([], 12)
	if list.size() > 1:
		line.add_child(Cards.skip(Switch.of(list.map(func(x: Dictionary) -> Dictionary: return {"id": str(int(x.months)), "name": _span(x)}), str(int(_months[law])), func(to: String) -> void:
			_months[law] = int(to)
			_time(), 150.0)))
	line.add_child(Cards.skip(_run))
	_body.add_child(line)
	_state = Kit.col(8)
	_body.add_child(_state)
	_time()
	var s: Dictionary = await Net.ask("lab.status")
	if s.ok and is_inside_tree() and s.result.get("running", false):
		_progress(s.result)

func _span(x: Dictionary) -> String:
	return I18n.count("did.span.whole", int(x.months), {"n": int(x.months)}) if x.whole else Kit.t("did.span", {"n": int(x.months)})

func _time() -> void:
	Kit.clear(_state)
	for x: Dictionary in _facts.choices:
		if int(x.months) == int(_months[law]) and x.seconds != null:
			var n := maxi(1, ceili(float(x.seconds) / 60.0))
			_state.add_child(Poster.note(Kit.t("did.time", {"n": I18n.count("guide.expect.minutes", n, {"n": n})})))

func _begin() -> void:
	_run.disabled = true
	var r: Dictionary = await Net.ask("guide.measure", {"law": law, "months": int(_months[law])})
	if r.ok:
		_going[str(r.result.name)] = law
		return
	if is_inside_tree():
		_run.disabled = false
	Game.notice.emit(r.error, true)

func _pushed(kind: String, data: Variant) -> void:
	if kind != "lab" or not data is Dictionary or not is_instance_valid(_run):
		return
	if data.get("running", false):
		_progress(data)
	elif data.has("error"):
		_run.disabled = not Game.can_act()
		Kit.clear(_state)
		_state.add_child(Kit.para(I18n.error(str(data.error)), 15, Look.AMBER))
	else:
		_fill()

func _progress(s: Dictionary) -> void:
	_run.disabled = true
	Kit.clear(_state)
	var k := float(s.done) / maxf(float(s.total), 1.0)
	_state.add_child(Cards.skip(Kit.row([Kit.fixed(Kit.text(Kit.t("did.running" if _going.has(str(s.name)) else "guide.expect.running", {"percent": I18n.percent(k, 0)}), 15), 210), Kit.wide(ScaleBar.of([[k, Book.ink("record")]], 1.0, [], 14.0)), Kit.button(Kit.t("lab.cancel"), func() -> void: await Net.ask("lab.cancel"))], 12)))

static func _finely(v: float) -> int:
	return 1 if absf(v) >= 0.001 else 2 if absf(v) >= 0.0001 else 3

static func _plus(v: float, text: String) -> String:
	return ("+" if v > 0.0 else "−" if v < 0.0 else "") + text

static func said(x: Dictionary, v: float, room: float, all: Variant) -> String:
	if all != null:
		return _plus(float(all), I18n.local(absf(float(all))))
	var digits := _finely(room)
	if x.points:
		return _plus(v, I18n.num(absf(v) * 100.0, digits)) + " " + Kit.t("cards.points")
	return _plus(v, I18n.percent(absf(v), digits))

static func lead(x: Dictionary) -> String:
	return said(x, float(x.value), float(x.value), x.money[0] if x.money != null else null)

static func _ends(x: Dictionary) -> Dictionary:
	var room := maxf(absf(float(x.low)), absf(float(x.high)))
	return {"low": said(x, float(x.low), room, x.money[1] if x.money != null else null), "high": said(x, float(x.high), room, x.money[2] if x.money != null else null)}

static func row(x: Dictionary, money: Dictionary) -> Control:
	var words := Kit.col(0)
	words.add_child(Kit.para(Poster.capital(str(x.name)), 15, Look.TEXT if x.real else Look.TEXT_DIM, Look.ui_medium))
	if x.real:
		var close := absf(float(x.now) - float(x.without))
		var show := func(v: float) -> String: return Reason.whole({"unit": x.unit, "money": money}, close).call(v) if str(x.unit) in Reason.SHARES else CardBody.show(v, str(x.unit), money)
		var beside := {"now": show.call(float(x.now)), "without": show.call(float(x.without))}
		if beside.now != beside.without:
			words.add_child(Kit.para(Kit.t("did.flow" if x.flow else "did.line", beside), 13, Look.TEXT_DIM))
	var ends := _ends(x)
	words.add_child(Kit.para(Kit.t("did.noise" if not x.real else "did.exact" if ends.low == ends.high else "did.range", ends), 13, Look.TEXT_DIM))
	var line := Kit.row([Kit.wide(words)], 12)
	if x.real:
		var side := Kit.col(-2)
		var n := Kit.number(lead(x), Reason.tone(float(x.value), int(x.good)) if int(x.good) != 0 else Look.TEXT, 18)
		n.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		side.add_child(n)
		if x.flow:
			var share := Kit.text(Kit.t("did.gdp", {"n": I18n.percent(absf(float(x.value)), _finely(float(x.value)) + 1)}), 13, Look.TEXT_DIM)
			share.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
			side.add_child(share)
		line.add_child(side)
	return Cards.attach(line, str(x.topic))

func _result(d: Dictionary) -> void:
	var own: Array = d.rows.filter(func(x: Dictionary) -> bool: return x.own)
	var other: Array = d.rows.filter(func(x: Dictionary) -> bool: return not x.own and x.real)
	var dim: Array = d.rows.filter(func(x: Dictionary) -> bool: return not x.own and not x.real)
	_body.add_child(Cards.skip(Kit.para(I18n.count("did.lead", int(d.months), {"n": int(d.months)}), 16, Look.TEXT, Look.ui_bold)))
	if not d.rows.any(func(x: Dictionary) -> bool: return x.real):
		_body.add_child(Cards.skip(Kit.para(Kit.t("did.nothing"), 16)))
	for part: Array in [["did.own", own], ["did.other", other]]:
		if part[1].is_empty():
			continue
		_body.add_child(Kit.heading(Kit.t(part[0])))
		for x: Dictionary in part[1]:
			_body.add_child(row(x, _facts.money))
	if not dim.is_empty():
		_body.add_child(Cards.skip(Kit.para(Kit.t("did.unclear", {"list": ", ".join(dim.map(func(x: Dictionary) -> String: return str(x.name)))}), 13, Look.TEXT_DIM)))
	var notes: Array = [Kit.t("did.note", {"date": I18n.date(int(d.until)), "copies": int(d.copies), "sure": I18n.percent(d.sure, 0)}), Kit.t("did.same" if d.same else "did.unlike")]
	if int(d.lost) > 0:
		notes.append(Kit.t("did.lost", {"lost": int(d.lost), "orders": int(d.orders)}))
	_body.add_child(Poster.note(" ".join(notes)))
