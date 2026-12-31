class_name Reason
extends RefCounted

const FIGURES := ["growth", "inflation", "unemployment", "balance", "balance_gdp", "debt", "debt_gdp", "bond_yield", "policy_rate", "wage", "fx", "trade.balance", "approval", "stability", "polls"]
const SHARES := ["percent", "percent0", "rate", "signed", "index100"]
const EXACT := ["wage", "rate_usd"]

static func _digits(room: float) -> int:
	return clampi(1 - floori(log(maxf(room, 1e-9)) / log(10.0)), 0, 4)

static func shares(unit: String) -> bool:
	return unit in SHARES

static func whole(d: Dictionary, room: float) -> Callable:
	var unit := str(d.unit)
	var money: Dictionary = d.get("money", {})
	if unit == "index100":
		return func(v: float) -> String: return I18n.num(v * 100.0, 1)
	if unit in SHARES:
		var n := maxi(1, _digits(room * 100.0)) if unit != "percent0" else _digits(room * 100.0)
		return func(v: float) -> String: return I18n.percent(v, mini(n, 3))
	if unit in EXACT:
		var per := float(money.get("per_unit", 1.0)) if unit == "wage" else 1.0
		var n := _digits(room * per)
		return func(v: float) -> String: return "%s %s" % [I18n.num(v * per, n), str(money.get("code", ""))]
	return func(v: float) -> String: return CardBody.show(v, unit, money)

static func step(d: Dictionary, room: float) -> Callable:
	var unit := str(d.unit)
	if unit in SHARES:
		var n := clampi(_digits(room * 100.0), 1, 3)
		return func(v: float) -> String: return I18n.num(v * 100.0, n)
	return whole(d, room)

static func signed(say: Callable, v: float) -> String:
	return ("+" if v > 0.0 else "") + str(say.call(v))

static func tone(v: float, good: int) -> Color:
	return Look.TEXT_DIM if v * good == 0.0 else Look.GREEN if v * good > 0.0 else Look.fill(Look.RED)

static func moved(d: Dictionary) -> float:
	return d.parts.reduce(func(n: float, x: Dictionary) -> float: return maxf(n, absf(float(x.value))), absf(float(d.to) - float(d.from)))

static func picker(p: PanelBase, now: String, pick: Callable) -> Control:
	var o := OptionButton.new()
	for k: String in FIGURES:
		o.add_item(Kit.t("why.figure." + k))
	var at := FIGURES.find("polls" if now.begins_with("party:") else now)
	if at < 0:
		o.add_item(Kit.t("why.figure.other"))
		at = FIGURES.size()
	o.select(at)
	o.item_selected.connect(func(i: int) -> void:
		if i < FIGURES.size():
			pick.call(FIGURES[i])
			p.reload())
	return Cards.skip(o)

static func terms(p: PanelBase, list: Array, now: int, pick: Callable) -> Control:
	return Switch.of(list.map(func(n: int) -> Dictionary: return {"id": str(n), "name": Kit.t("why.month" if n == 1 else "why.months", {"n": n})}), str(now), func(to: String) -> void:
		pick.call(int(to))
		p.reload(), 104.0)

static func sides(p: PanelBase, d: Dictionary, pick: Callable) -> Control:
	return Switch.of(d.sides.map(func(x: Dictionary) -> Dictionary: return {"id": str(x.id), "name": Poster.capital(str(x.name))}), str(d.sides.filter(func(x: Dictionary) -> bool: return x.trail == d.trail)[0].id), func(to: String) -> void:
		pick.call(to)
		p.reload(), 110.0)
