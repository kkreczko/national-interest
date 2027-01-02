class_name Way
extends RefCounted

static var stub := {}

static func ask(method: String, params := {}) -> Array:
	var kind := method.get_slice(".", 1)
	var q: Dictionary = params.merged({"lang": I18n.lang})
	if stub.has(kind):
		return [true, stub[kind]]
	var r: Dictionary = await Net.ask(method, q)
	if not r.ok:
		return [false, []]
	return [true, r.result.get(kind, [])]

static func actions(page := "", args := {}) -> Array:
	var q := {"page": page} if page != "" else {}
	var kind := page.get_slice("/", 0)
	var about: bool = kind in ["country", "region"] and args.has(kind)
	if about:
		q.item = "%s:%d" % [kind, int(args[kind])]
	var got: Array = await ask("guide.actions", q)
	return [got[0], got[1].map(func(x: Dictionary) -> Dictionary: return _aimed(x, kind, int(args[kind])))] if about else got

static func _aimed(x: Dictionary, kind: String, id: int) -> Dictionary:
	if not x.get("order") is Dictionary:
		return x
	var id_of := str(x.order.get("action", x.id))
	var given: Dictionary = x.order.get("params", {})
	if given.has(kind) or not Game.action_def(id_of).get("params", []).any(func(p: Dictionary) -> bool: return p.id == kind and p.type == kind):
		return x
	return x.merged({"order": {"action": id_of, "params": given.merged({kind: id})}}, true)

static func alerts() -> Array:
	return await ask("guide.alerts")

static func known() -> Array:
	return Game.defs.get("actions", []).filter(func(a: Dictionary) -> bool: return not a.editor).map(func(a: Dictionary) -> Dictionary: return {"id": str(a.id), "title": Game.action_text(a.id), "text": Game.action_text(a.id, true) if I18n.has("action.%s.desc" % a.id) else "", "order": {"action": str(a.id), "params": {}}, "blocked": null})

static func go(x: Dictionary) -> void:
	if x.get("order") is Dictionary:
		var o: Dictionary = x.order
		Game.open_panel.emit("action", {"action": str(o.get("action", x.id)), "params": o.get("params", {})})
	elif x.get("open") is Dictionary:
		to(x.open)

static func to(where: Dictionary) -> void:
	var page := str(where.get("page", ""))
	var a := {}
	if page.contains("/"):
		a.tab = page.get_slice("/", 1)
	var item: Variant = where.get("item")
	if item is Dictionary:
		a.merge(item, true)
	elif item is float or item is int:
		a["call" if page == "inbox" else "region" if page == "region" else "country"] = int(item)
	elif item is String and item != "":
		var kind: String = item.get_slice(":", 0)
		if page == "inbox":
			a.call = item
		elif kind in ["country", "region"] and item.contains(":"):
			a[kind] = int(item.get_slice(":", 1))
		elif kind in ["person", "firm"] and item.contains(":"):
			a[kind] = item
		else:
			a.item = item
	Game.open_panel.emit(page.get_slice("/", 0), a)
