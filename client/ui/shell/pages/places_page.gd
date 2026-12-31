class_name PlacesPage
extends RefCounted

const LOOKS := {
	"unemployment": ["hot", "plain"], "output": ["split", "ratio"], "people": ["split", "change"], "approval": ["split", "half"], "mood": ["split", "half"],
	"unrest": ["hot", "zero"], "damage": ["hot", "zero"], "transport": ["cool", "plain"], "housing": ["cool", "plain"],
}
const TOPICS := {"unemployment": "unemployment", "people": "population", "approval": "approval", "unrest": "unrest", "damage": "region.damage", "transport": "region.transport", "housing": "region.housing"}
static var _figure := "unemployment"

static func fill(p: PanelBase) -> void:
	if LOOKS.has(p.args.get("figure", "")):
		_figure = p.args.figure
	p.args.erase("figure")
	var got: Variant = await p.get_data("office.regions", {"figure": _figure})
	if got == null:
		return
	p.add(OfficePage._choice(p, got.figures.map(func(k: String) -> Array: return [k, Kit.t("shell.places." + k)]), _figure, func(k: String) -> void: _figure = k))
	var rows: Array = got.list.filter(func(r: Dictionary) -> bool: return r.values.any(func(v: Variant) -> bool: return v != null))
	if rows.is_empty():
		p.add(Poster.note(Kit.t("ui.first_month.note")))
		return
	var kind: String = LOOKS[_figure][1]
	if kind == "change":
		rows = rows.map(func(r: Dictionary) -> Dictionary: return {"region": r.region, "name": r.name, "values": _since(r.values)})
	rows.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return _last(a) > _last(b))
	var all: Array = []
	for r: Dictionary in rows:
		all.append_array(r.values.filter(func(v: Variant) -> bool: return v != null))
	var low: float = all.min()
	var high: float = all.max()
	var digits := OfficePage._digits(all)
	var middle := 1.0 if kind == "ratio" else 0.5 if kind == "half" else 0.0
	var ours := _last(rows[0])
	var least := _last(rows.back())
	var say := func(v: float) -> String: return I18n.percent(v, digits)
	if kind == "change":
		say = func(v: float) -> String: return ("+" if v > 0.0 else "") + I18n.percent(v, digits)
	if kind in ["ratio", "change", "half"]:
		var far := maxf(maxf(absf(low - middle), absf(high - middle)), 1e-4)
		low = middle - far
		high = middle + far
	elif kind == "zero":
		low = 0.0
	p.section(Kit.t("shell.places." + _figure))
	p.add(Poster.note(Kit.t("shell.places.%s.about" % _figure) + " " + Kit.t("shell.places.about")))
	if rows.size() > 1 and ours > least:
		p.add(Cards.skip(Kit.para(Kit.t("shell.places.span", {"top": rows[0].name, "high": say.call(ours), "last": rows.back().name, "low": say.call(least)}), 15)))
	var ramp := Look.colours(Looks.RAMPS[LOOKS[_figure][0]])
	p.add(_legend(ramp, say.call(low), say.call(high)))
	var chart := Mosaic.of(rows, int(got.from), say, ramp, low, high)
	chart.set_meta("called", Kit.t("shell.places." + _figure))
	p.add(Cards.attach(chart, TOPICS[_figure]) if TOPICS.has(_figure) and not TOPICS[_figure].begins_with("region.") else Cards.skip(chart))

static func _last(r: Dictionary) -> float:
	for i in range(r.values.size() - 1, -1, -1):
		if r.values[i] != null:
			return float(r.values[i])
	return -INF

static func _since(values: Array) -> Array:
	var known := values.filter(func(v: Variant) -> bool: return v != null)
	return values.map(func(v: Variant) -> Variant: return null if v == null else float(v) / maxf(float(known[0]), 1e-9) - 1.0)

static func _legend(ramp: PackedColorArray, low: String, high: String) -> Control:
	var steps := Kit.row([], 1)
	for c: Color in ramp:
		var spot := ColorRect.new()
		spot.color = c
		spot.custom_minimum_size = Vector2(30, 12)
		spot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		steps.add_child(spot)
	steps.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	return Cards.skip(Kit.row([Kit.text(low, 13, Look.TEXT_DIM), steps, Kit.text(high, 13, Look.TEXT_DIM), Kit.fill()], 8))
