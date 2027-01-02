class_name Moved
extends RefCounted

const LEAST := 0.0005

static func say(v: float, unit: String, money: Dictionary) -> String:
	var plus := "+" if v > 0.0 else ""
	if unit == "index100":
		return Kit.signed(v) + "%"
	if unit in Reason.SHARES:
		return "%s%s %s" % [plus, I18n.num(v * 100.0, 1 if absf(v) >= 0.01 else 2), Kit.t("cards.points")]
	if unit in Reason.EXACT:
		var x := v * (float(money.get("per_unit", 1.0)) if unit == "wage" else 1.0)
		return "%s%s %s" % [plus, I18n.num(x, 0 if absf(x) >= 10.0 else 3), str(money.get("code", ""))]
	return CardBody.show(v, unit, money, true)

static func any(d: Dictionary) -> bool:
	return not d.get("moved", []).is_empty() or not d.get("builds", []).is_empty()

static func _door(x: Dictionary) -> Control:
	var go := Callable()
	if x.get("open") is Dictionary:
		var a: Dictionary = x.open
		go = func() -> void: Game.open_panel.emit(str(a.panel), a)
	elif x.get("figure") != null:
		go = func() -> void: Game.open_panel.emit("chronicle", {"tab": "why", "figure": str(x.figure)})
	if not go.is_valid():
		return Kit.fixed(Cards.skip(Control.new()), 26)
	var b := Poster.square("onward", func() -> void:
		Cards.close_all()
		go.call())
	b.custom_minimum_size = Vector2(26, 26)
	return Cards.skip(b)

static func _row(x: Dictionary, value: String, tone: Color, part: String, subject: String) -> Control:
	var words := Poster.capital(str(x.name))
	var name: Control = CardBody.link(words, str(x.topic), subject) if x.get("topic") != null else Cards.skip(Kit.para(words, 15))
	var right := Kit.col(-3)
	right.size_flags_horizontal = Control.SIZE_SHRINK_END
	for l: Label in [Kit.number(value, tone, 16), Kit.text(part, 12, Look.TEXT_DIM)]:
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		right.add_child(l)
	return Kit.row([Kit.wide(name), right, _door(x)], 10)

static func rows(d: Dictionary, subject := "") -> Array:
	var money: Dictionary = d.get("money", {})
	var out: Array = d.moved.map(func(x: Dictionary) -> Control: return _row(x, say(float(x.value), str(x.unit), money), Reason.tone(float(x.value), int(x.good)), Kit.t("moved.part", {"n": I18n.percent(x.share, 0)}), subject))
	for x: Dictionary in d.builds:
		var push := float(x.value)
		out.append(_row(x, Kit.t("goods.passes", {"n": Kit.signed(push) + "%"}) if absf(push) >= LEAST else Kit.t("moved.still"), Look.TEXT_DIM if absf(push) < LEAST else Look.fill(Look.RED) if push > 0.0 else Look.GREEN, Kit.t("goods.of_cost", {"n": I18n.percent(x.share, 0)}), subject))
	return out
