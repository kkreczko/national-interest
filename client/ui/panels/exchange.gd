extends PanelBase

const SORTS := ["value", "month", "fall", "year", "pe", "yield", "volume", "foreign", "rating"]
const SECTORS := ["", "service", "high", "heavy", "light", "utility", "mining", "agri", "military"]
var _money := {"per_unit": 1.0, "code": "USD"}

func title() -> String:
	return Kit.t("panel.exchange")

func tabs() -> Array:
	return ["floor", "companies", "exchanges", "state_shares"]

func _cash(x: float) -> String:
	return I18n.money(x * float(_money.per_unit), _money.code)

func _price(x: float) -> String:
	return I18n.num(x * float(_money.per_unit), 2)

func _firm_link(f: Dictionary) -> Button:
	var id := str(f.id)
	var b := Kit.link(f.name, func() -> void:
		args = {"firm": id}
		tab = "companies"
		reload())
	Cards.attach(b, id)
	return b

func _place() -> Dictionary:
	return {"country": args.country} if args.has("country") else {}

func _pick(options: Array, prefix: String, key: String, topic: String) -> OptionButton:
	var o := OptionButton.new()
	for x in options:
		o.add_item(Kit.t(prefix + (x if x != "" else "all")))
	o.select(maxi(options.find(str(args.get(key, options[0]))), 0))
	o.item_selected.connect(func(i: int) -> void:
		args[key] = options[i]
		args.erase("offset")
		reload())
	return Cards.attach(o, topic)
