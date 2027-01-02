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
	if kind in ["country", "region"] and args.has(kind):
		q.item = "%s:%d" % [kind, int(args[kind])]
	return await ask("guide.actions", q)

static func alerts() -> Array:
	return await ask("guide.alerts")

static func known() -> Array:
	return Game.defs.get("actions", []).filter(func(a: Dictionary) -> bool: return not a.editor).map(func(a: Dictionary) -> Dictionary: return {"id": str(a.id), "title": Game.action_text(a.id), "text": Game.action_text(a.id, true) if I18n.has("action.%s.desc" % a.id) else "", "order": {"action": str(a.id), "params": {}}, "blocked": null})

static func go(x: Dictionary) -> void:
	if x.has("run"):
		x.run.call()
	elif x.get("order") is Dictionary:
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
		elif kind in ["country", "region"] and item.contains(":") and page.get_slice("/", 0) == kind:
			a[kind] = int(item.get_slice(":", 1))
		elif kind == "person" and page.begins_with("people/card") or kind == "firm" and page in ["economy/firms", "exchange/companies"]:
			a[kind] = item
		else:
			a.item = item
	Game.open_panel.emit(page.get_slice("/", 0), a)
