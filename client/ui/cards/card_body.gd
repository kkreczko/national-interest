class_name CardBody
extends RefCounted

const LIMIT := 9
const TOUCHED := 5

static func show(v: float, unit: String, money: Dictionary, sign := false) -> String:
	var per := float(money.get("per_unit", 1.0))
	var code := str(money.get("code", "USD"))
	var out := ""
	match unit:
		"money": out = I18n.money(v * per, code)
		"usd": out = I18n.money(v, "USD")
		"hours": out = RecordView.value("hours", v)
		"dollars": out = I18n.num(v) + " USD"
		"rate": out = I18n.percent(v, 2)
		"percent": out = I18n.percent(v, 1)
		"percent0": out = I18n.percent(v, 0)
		"index": out = I18n.percent(v, 0)
		"signed", "opinion": return Kit.signed(v) + "%"
		"points": out = I18n.num(v, 1)
		"gain": return Kit.signed(v, false) + " " + Kit.t("cards.per_month")
		"number", "people1", "score": out = I18n.num(v, 0 if unit != "people1" else 1)
		"number1": out = I18n.num(v, 1)
		"degrees": out = I18n.num(v, 1) + " °C"
		"number2": out = I18n.num(v, 2)
		"people":
			if absf(v) >= 1000.0:
				out = I18n.num(v / 1000.0, 1) + " " + Kit.t("unit.million")
			else:
				out = I18n.num(v, 0 if absf(v) >= 10.0 else 1) + " " + Kit.t("unit.thousand")
		"homes_k": out = I18n.num(v, 1) + " " + Kit.t("unit.thousand")
		"homes":
			var x := v * per
			out = I18n.money(x / 1000.0, code) if absf(x) >= 1000.0 else "%s %s %s" % [I18n.num(x, 0 if absf(x) >= 10.0 else 1), Kit.t("unit.thousand"), code]
		"wage": out = I18n.num(v * per) + " " + code
		"price": out = I18n.num(v * per, 2) + " " + code
		"rate_usd": out = I18n.num(v, 2) + " " + code
		"index100": out = I18n.num(v * 100.0)
		"weeks": out = I18n.num(v, 1) + " " + Kit.t("unit.weeks")
		"months": out = Kit.t("cards.months", {"n": I18n.num(v, 0 if is_equal_approx(v, roundf(v)) else 1)})
		"years": out = Kit.t("cards.years", {"n": I18n.num(v)})
		"life": return Kit.t("cards.years", {"n": Kit.signed(v, false)})
		"twh": out = I18n.num(v, 0 if absf(v) >= 10.0 else 1) + " TWh"
		"twh1": out = I18n.num(v, 1) + " TWh"
		"coin": out = I18n.num(v, 2) + " USD"
		_: out = I18n.num(v, 1)
	return "+" + out if sign and v > 0 else out

static func link(text: String, topic: String, subject := "", size := 15) -> Control:
	var b := Kit.link(text, func() -> void: pass, size)
	b.pressed.connect(func() -> void:
		if topic.contains(":"):
			Cards.go(topic)
		else:
			Cards.jump(topic, b))
	b.set_meta("card", topic)
	if subject != "":
		b.set_meta("card_subject", subject)
	return b

static func _title(s: String) -> Control:
	var c := Kit.col(2)
	c.add_child(Kit.line())
	c.add_child(Kit.text(s, 14, Look.TEXT_DIM, Look.caps))
	return c

static func _name(x: Dictionary, subject: String, size := 15) -> Control:
	var c: Control = link(Poster.capital(str(x.name)), str(x.topic), subject, size) if x.has("topic") else Kit.text(Poster.capital(str(x.name)), size)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return c

static func build(box: Container, d: Dictionary, topic: String, subject: String) -> void:
	var unit := str(d.get("unit", ""))
	var money: Dictionary = d.get("money", {})
	var good := float(d.get("good", 0))
	_head(box, d, unit, money, subject)
	if str(d.get("about", "")) != "":
		box.add_child(Cards.rich(str(d.about), 16))
	_past(box, d, unit, money, good)
	if d.has("note"):
		box.add_child(Kit.dim(str(d.note), 14))
	_facts(box, d, unit, money, subject)
	_parts(box, d, unit, money, good, subject)
	_changes(box, d, good)
	_minds(box, d, topic)
	_touches(box, d, subject)
	_affects(box, d)
	_levers(box, d)
	var foot := Kit.dim(Kit.t("cards.hint.pin") if topic != "" else "", 12)
	foot.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	box.add_child(foot)

static func _head(box: Container, d: Dictionary, unit: String, money: Dictionary, subject: String) -> void:
	var names := Kit.col(0)
	var title := Kit.para(Poster.capital(str(d.name)), 20, Look.TEXT, Look.caps_bold)
	title.add_theme_constant_override("line_spacing", -3)
	names.add_child(title)
	var v: Dictionary = d.get("value", {})
	if d.kind != "entity" and d.has("subject_name") and str(d.subject) != "country:%d" % Game.me() and not str(d.name).contains(str(d.subject_name)):
		names.add_child(Kit.text(str(d.subject_name), 14, Look.TEXT_DIM))
	var right := Kit.col(0)
	right.size_flags_horizontal = Control.SIZE_SHRINK_END
	var known := str(d.get("knowledge", "exact"))
	var shown := ""
	if v.has("text"):
		shown = str(v.text)
	elif v.has("now"):
		shown = ("≈ " if known == "estimate" else "") + show(float(v.now), unit, money)
	elif d.kind == "metric" and known == "unknown":
		shown = "?"
	if shown != "":
		if shown.length() > 22:
			box.add_child(Kit.row([names]))
			box.add_child(Kit.para(shown, 18, Look.TEXT, Look.condensed_bold))
		else:
			right.add_child(Kit.number(shown, Look.TEXT, 23))
			box.add_child(Kit.row([names, right], 14))
	else:
		box.add_child(names)
	if known == "estimate":
		var words := Kit.t("cards.estimate")
		if d.has("range"):
			words = Kit.t("cards.range", {"a": show(float(d.range[0]), unit, money), "b": show(float(d.range[1]), unit, money)})
		box.add_child(Kit.para(words, 14, Look.AMBER))
	elif known == "unknown":
		box.add_child(Kit.para(Kit.t("cards.unknown"), 14, Look.AMBER))
	if d.has("cost"):
		_cost(box, d)

static func _cost(box: Container, d: Dictionary) -> void:
	var c: Dictionary = d.cost
	var f := Kit.flow([], 14)
	var m: Dictionary = d.get("money", {})
	for x in [["money", "treasury", "money"], ["capital", "capital", "number"], ["covert", "covert", "number"]]:
		var v: Variant = c.get(x[0])
		if v is float and absf(v) > 1e-9:
			f.add_child(Kit.row([link(Kit.t("cards.cost." + x[0]), x[1]), Kit.number(show(v, x[2], m))], 5))
	if f.get_child_count() == 0:
		f.add_child(Kit.dim(Kit.t("cards.cost.none"), 14))
	box.add_child(f)
	if d.has("sample"):
		box.add_child(Kit.para(Kit.t("cards.sample." + d.sample), 13, Look.TEXT_DIM))

static func _past(box: Container, d: Dictionary, unit: String, money: Dictionary, good: float) -> void:
	var v: Dictionary = d.get("value", {})
	if v.has("series") and v.series.size() > 2:
		var l := LineChart.new()
		l.spark = true
		l.custom_minimum_size = Vector2(0, 38)
		l.mouse_filter = Control.MOUSE_FILTER_IGNORE
		box.add_child(l)
		l.show_series({"": v.series}, 0)
	if v.get("year_ago") != null and v.has("now"):
		var now := float(v.now)
		var was := float(v.year_ago)
		var r := Kit.row([Kit.wide(Kit.text(Kit.t("cards.year_ago"), 14, Look.TEXT_DIM)), Kit.text(show(was, unit, money), 14, Look.TEXT_DIM)], 8)
		var share := unit in ["percent", "percent0", "rate", "signed", "opinion", "index"]
		var by := now - was if share else (now / was - 1.0 if absf(was) > 1e-9 and was > 0 and now > 0 else 0.0)
		if absf(by) > 0.0004:
			r.add_child(Kit.number(Kit.signed(by) + ("" if share else "%") + (" " + Kit.t("cards.points") if share else ""), Look.score(signf(by) * good * 0.6), 14))
		box.add_child(r)

static func _facts(box: Container, d: Dictionary, unit: String, money: Dictionary, subject: String) -> void:
	if d.get("facts", []).is_empty():
		return
	var c := Kit.col(2)
	for x in d.facts:
		var text := (I18n.error(str(x.text)) if x.get("unit") == "error" else str(x.text)) if x.has("text") else show(float(x.value), str(x.get("unit", unit)), money)
		if x.has("text") and text.length() > 26:
			c.add_child(Kit.row([_name({"name": x.name}, ""), Kit.wide(_value(x, text, subject), 1.6)], 8))
		else:
			c.add_child(Kit.row([_name(x if not x.has("text") else {"name": x.name}, subject), _value(x, text, subject)], 8))
	box.add_child(c)

static func _value(x: Dictionary, text: String, subject: String) -> Control:
	if x.has("text") and x.has("topic"):
		var b := link(text, str(x.topic), subject)
		b.alignment = HORIZONTAL_ALIGNMENT_RIGHT
		if text.length() > 26:
			b.clip_text = true
			b.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		return b
	var l := Kit.number(text, Look.TEXT, 15)
	if text.length() > 26:
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return l

static func _parts(box: Container, d: Dictionary, unit: String, money: Dictionary, good: float, subject: String) -> void:
	var list: Array = d.get("parts", []).filter(func(x: Dictionary) -> bool: return absf(float(x.value)) > 1e-9)
	if list.is_empty():
		return
	box.add_child(_title(Kit.t("cards.parts")))
	var mixed := list.any(func(x: Dictionary) -> bool: return x.value < 0) and list.any(func(x: Dictionary) -> bool: return x.value > 0)
	var top := 1e-12
	for x in list:
		top = maxf(top, absf(float(x.value)))
	var room := 0.0
	for x in list:
		room = maxf(room, ceilf(Look.condensed_bold.get_string_size(show(float(x.value), unit, money, mixed), HORIZONTAL_ALIGNMENT_LEFT, -1, Look.sized(15)).x) + 6.0)
	var c := Kit.col(2)
	var others := 0.0
	for i in list.size():
		var x: Dictionary = list[i]
		if i >= LIMIT and list.size() > LIMIT + 1:
			others += float(x.value)
			continue
		c.add_child(_part(x, unit, money, good, mixed, top, subject, room))
	if absf(others) > 1e-9:
		c.add_child(_part({"name": Kit.t("cards.others"), "value": others}, unit, money, good, mixed, top, subject, room))
	if d.has("total"):
		c.add_child(Kit.row([Kit.wide(Kit.text(str(d.total.name), 15, Look.TEXT, Look.ui_bold)), Kit.number(show(float(d.total.value), unit, money), Look.TEXT, 15)], 8))
	box.add_child(c)

static func _part(x: Dictionary, unit: String, money: Dictionary, good: float, mixed: bool, top: float, subject: String, room := 112.0) -> Control:
	var v := float(x.value)
	var tone := Look.score(signf(v) * (good if good != 0.0 else 1.0) * 0.6) if mixed else Look.TEXT
	var bar: Control = Kit.signed_bar(v / top, 74) if mixed else Kit.bar(absf(v) / top, Look.BLUE, 7, 74)
	if mixed:
		bar.color = tone
	var name: Control = _name(x, subject) if x.has("topic") else Kit.wide(Kit.para(Poster.capital(str(x.name)), 15))
	return Kit.row([name, bar, Kit.fixed(Kit.number(show(v, unit, money, mixed), tone, 15), room)], 8)

static func _changes(box: Container, d: Dictionary, good: float) -> void:
	var list: Array = d.get("changes", []).filter(func(x: Dictionary) -> bool: return absf(float(x.value)) >= 0.0005)
	if list.is_empty():
		return
	box.add_child(_title(Kit.t("cards.changes")))
	var c := Kit.col(3)
	for x in list.slice(0, 7):
		var words := Kit.col(-2)
		words.add_child(Kit.para(str(x.text), 15))
		if x.get("cause") != null and str(x.cause) != "" and str(x.cause) != str(x.text):
			words.add_child(Kit.dim(str(x.cause), 13))
		if x.get("by_model", false):
			words.add_child(Kit.text(Kit.t("minds.mark"), 13, Look.TEXT_DIM, Look.serif_italic))
		var n := Kit.number(Kit.signed(float(x.value), not x.get("points", false)), Look.score(signf(float(x.value)) * (good if good != 0.0 else 1.0) * 0.6), 15)
		n.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		c.add_child(Kit.row([words, Kit.fixed(n, 52)], 8))
	box.add_child(c)

static func _minds(box: Container, d: Dictionary, topic: String) -> void:
	for w in d.get("warnings", []):
		box.add_child(Kit.para(str(w), 14, Look.AMBER))
	if d.get("success") != null:
		box.add_child(Kit.row([Kit.wide(Kit.text(Kit.t("cards.success"), 15)), Kit.number(I18n.percent(float(d.success), 0), Look.TEXT, 15)]))
	var list: Array = d.get("minds", []) if d.get("minds") is Array else []
	if not list.is_empty():
		box.add_child(_title(Kit.t("cards.minds.raise" if str(d.get("topic", topic)).begins_with("policy.") else "cards.minds")))
		var c := Kit.col(2)
		for x in list:
			c.add_child(Kit.row([_name(x, ""), Kit.signed_bar(float(x.value) * 2.0, 90)], 8))
		box.add_child(c)
	if d.has("blocked"):
		box.add_child(Kit.para(Kit.t("cards.blocked", {"why": I18n.error(str(d.blocked))}), 15, Look.RED))

static func _touches(box: Container, d: Dictionary, subject: String) -> void:
	var t: Dictionary = d.get("touches", {})
	if not Moved.any(t):
		return
	box.add_child(_title(Kit.t("moved.title", {"n": int(t.months)})))
	for r: Control in Moved.rows(t, subject).slice(0, TOUCHED):
		box.add_child(r)

static func _affects(box: Container, d: Dictionary) -> void:
	var by := {}
	var order: Array = []
	for x in d.get("affects", []):
		if not by.has(x.how):
			by[x.how] = []
			order.append(x.how)
		by[x.how].append(x)
	if order.is_empty():
		return
	box.add_child(_title(Kit.t("cards.affects")))
	var lines: Array = []
	for how in order:
		lines.append("%s: %s" % [how, ", ".join(by[how].map(func(x: Dictionary) -> String: return "[[%s|%s]]" % [x.topic, str(x.name).left(1).to_lower() + str(x.name).substr(1) if not str(x.name).left(2) == str(x.name).left(2).to_upper() else str(x.name)]))])
	box.add_child(Cards.rich("\n".join(lines), 15))

static func _levers(box: Container, d: Dictionary) -> void:
	if d.get("levers", []).is_empty() and not d.has("panel"):
		return
	var f := Kit.flow([], 6)
	for x in d.get("levers", []):
		var b := Kit.button(str(x.text), func() -> void: pull(x))
		b.add_theme_font_size_override("font_size", 14)
		if x.has("topic"):
			b.set_meta("card", x.topic)
			b.set_meta("card_params", x.get("params", {}))
		f.add_child(b)
	if f.get_child_count() > 0:
		box.add_child(_title(Kit.t("cards.levers")))
		box.add_child(f)

static func pull(x: Dictionary) -> void:
	if x.has("action"):
		Game.open_panel.emit("action", {"action": x.action, "params": x.get("params", {})})
	else:
		var a: Dictionary = x.get("params", {}).duplicate()
		if str(x.get("tab", "")) != "":
			a.tab = x.tab
		Game.open_panel.emit(str(x.panel), a)
