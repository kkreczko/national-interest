class_name Why
extends VBoxContainer

const MOST := 7

static func of(topic: String, subject := "", tone: Variant = null, height := 190.0) -> Why:
	var w := Why.new()
	w.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	w.ready.connect(func() -> void: w._ask(topic, subject, tone, height))
	return w

func _ask(topic: String, subject: String, tone: Variant, height: float) -> void:
	var d := await Cards.fetch(topic, subject if subject != "" else Cards.subject_of(self))
	if not is_inside_tree() or d.get("parts", []).is_empty():
		return
	Kit.clear(self)
	add_child(Cards.attach(Export.coin(Fall.of(steps(d, tone), func(v: float) -> String: return CardBody.show(v, str(d.get("unit", "")), d.get("money", {})), height), d.get("money", {}) if str(d.get("unit", "")) == "money" else {}), topic, subject))

static func steps(d: Dictionary, tone: Variant = null) -> Array:
	var list: Array = d.parts.filter(func(x: Dictionary) -> bool: return absf(float(x.value)) > 1e-9)
	var whole := float(d.total.value) if d.has("total") else float(d.value.now)
	var small: Array = []
	var good := float(d.get("good", 0)) if list.any(func(x: Dictionary) -> bool: return float(x.value) < -absf(whole) * 0.01) else 0.0
	if list.size() > MOST:
		var by := list.duplicate()
		by.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return absf(float(a.value)) > absf(float(b.value)))
		small = by.slice(MOST - 1)
	var out: Array = list.filter(func(x: Dictionary) -> bool: return not x in small).map(func(x: Dictionary) -> Dictionary: return {"name": x.name, "value": float(x.value), "good": good})
	var rest: float = whole - out.reduce(func(n: float, x: Dictionary) -> float: return n + float(x.value), 0.0)
	if not small.is_empty() or absf(rest) > absf(whole) * 0.01:
		out.append({"name": Kit.t("cards.others"), "value": rest, "good": good})
	out.append({"name": str(d.total.name) if d.has("total") else str(d.name), "value": whole, "whole": true, "tone": tone if tone != null else Look.TEXT})
	return out
