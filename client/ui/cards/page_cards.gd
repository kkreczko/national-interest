class_name PageCards
extends RefCounted

static func name(id: String, args := {}) -> String:
	var who := str(args.get("who", ""))
	return Kit.t("pcard." + id) + (": " + who if who != "" else "")

static func topic(id: String, key: String) -> String:
	return "own.%s.%s" % [id, key.replace(":", "_").replace("/", "_")]

static func give(c: Control, id: String, key: String, value: Variant = null, unit := "", more := {}, args := {}) -> Control:
	var card := {"name": name(id, args), "about": Kit.t("pcard.%s.about" % id, args), "unit": unit, "value": {} if value == null else {"now": float(value)}}
	return Cards.tell(c, topic(id, key), card.merged(more))

static func fact(key: String, value: float, unit: String, link := "") -> Dictionary:
	var x := {"name": Kit.t("pcard.fact." + key), "value": value, "unit": unit}
	if link != "":
		x.topic = link
	return x

static func said(key: String, text: String, link := "") -> Dictionary:
	var x := {"name": Kit.t("pcard.fact." + key), "value": 0.0, "text": text}
	if link != "":
		x.topic = link
	return x

static func parts(list: Array, whole: float) -> Array:
	var out: Array = list.filter(func(x: Dictionary) -> bool: return absf(float(x.value)) > 1e-9)
	var left: float = out.reduce(func(n: float, x: Dictionary) -> float: return n - float(x.value), whole)
	if absf(left) > 0.004 * maxf(absf(whole), 0.01):
		out = out + [{"name": Kit.t("cards.others"), "value": left}]
	return out

static func lever(action: String, params := {}) -> Dictionary:
	return {"text": Game.action_text(action), "topic": "action." + action, "action": action, "params": params}

static func cell(words: String, id: String, key: String, value: Variant = null, unit := "", more := {}, args := {}, tone := Look.TEXT) -> Control:
	return give(Kit.number(words, tone, 15), id, key, value, unit, more, args)

static func head(id: String) -> String:
	var at := topic(id, "head")
	Cards.tell(Control.new(), at, {"kind": "term", "name": name(id), "about": Kit.t("pcard.%s.about" % id)}).free()
	return at
