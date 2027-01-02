extends PanelBase

const FIRM_SORT := ["revenue", "profit", "loss", "workers", "debt", "value"]
var _money := {"code": "USD", "per_unit": 1.0, "fx": 1.0}

func title() -> String:
	return Kit.t("panel.economy")

func tabs() -> Array:
	return ["overview", "goods", "goods_chain", "market", "industry", "firms", "trade", "energy", "finance", "housing", "logistics", "shadow", "crypto"]

func _cash(x: float) -> String:
	return I18n.money(x * float(_money.per_unit), _money.code)

func _home(x: float) -> String:
	var v := x * float(_money.per_unit)
	if absf(v) >= 1000.0:
		return I18n.money(v / 1000.0, _money.code)
	return I18n.num(v, 0 if absf(v) >= 10.0 else 1) + " " + Kit.t("unit.thousand") + " " + str(_money.code)

func _usd(x: float) -> String:
	return I18n.money(x, "USD")

func _take(x: Dictionary) -> void:
	if x.has("money"):
		_money = x.money

func _go(where: String, key: String, id: String, label: String, topic: String) -> Button:
	var b := Kit.link(label, func() -> void:
		args = {key: id}
		tab = where
		reload())
	Cards.attach(b, topic)
	return b

func _good_link(g: Dictionary) -> Button:
	return _go("goods", "good", g.id, g.name, "good.price/" + str(g.id))

func _picker(options: Array, now: String, prefix: String, key: String) -> OptionButton:
	var o := OptionButton.new()
	for x in options:
		o.add_item(Kit.t(prefix + x))
	o.select(maxi(options.find(now), 0))
	o.item_selected.connect(func(i: int) -> void:
		args[key] = options[i]
		reload())
	return o

func _number(x: Dictionary) -> int:
	var id: Variant = x.get("id")
	return int(str(id).get_slice(":", 1)) if str(id).begins_with("country:") else (int(id) if id is float or id is int else _by_iso(str(id)))

func _nation(x: Dictionary) -> Control:
	var c := _number(x)
	if c < 0 and str(x.get("id", "")).contains(":"):
		return Kit.entity(str(x.id), str(x.get("name", "")))
	return Panels.country(c) if c >= 0 else Kit.text(str(x.get("name", "")))

func _by_iso(iso: String) -> int:
	for i in Game.defs.countries.size():
		if Game.defs.countries[i].iso3 == iso:
			return i
	return -1
