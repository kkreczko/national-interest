class_name GodPlan
extends RefCounted

static var branches: Array = [{"name": "", "steps": []}, {"name": "", "steps": []}]
static var years := 3
static var runs := 1
static var countries: Array = []
static var shown := ""

static func add(action: String, params: Dictionary) -> void:
	branches[-1].steps.append({"action": action, "params": params.duplicate(true), "after": 0})

static func title(i: int) -> String:
	var n: String = branches[i].name
	return n if n.strip_edges() != "" else Kit.t("lab.branch", {"n": char(65 + i)})

static func plan(name: String) -> Dictionary:
	var list: Array = []
	for i in branches.size():
		list.append({"name": title(i), "steps": branches[i].steps})
	return {"name": name, "years": years, "runs": runs, "countries": countries, "branches": list}

static func target_text(target: Variant, rich := false) -> String:
	if target is String:
		return _name(target, rich)
	if not target is Dictionary:
		return Kit.t("god.target.world")
	var out: Array[String] = []
	if target.get("world", false):
		out.append(Kit.t("god.target.world"))
	for g in target.get("groups", []):
		out.append(group_text(str(g)))
	var land: Array = target.get("states", []) + target.get("regions", [])
	for x in land.slice(0, 4):
		out.append(_name(str(x), rich))
	if land.size() > 4:
		out.append(Kit.t("god.target.more", {"n": land.size() - 4}))
	if not target.get("except", []).is_empty():
		out.append(Kit.t("god.target.except", {"who": ", ".join(PackedStringArray(target.except.map(func(x: Variant) -> String: return _name(str(x)))))}))
	if target.has("subject"):
		out.append(_name(str(target.subject), rich))
	return ", ".join(out) if not out.is_empty() else Kit.t("god.target.world")

static func sets() -> Array:
	var names: Array = ["world", "continent:Africa", "continent:Asia", "continent:Europe", "continent:North America", "continent:Oceania", "continent:South America", "regime:democratic", "regime:other", "income:low", "income:middle", "income:high", "nuclear", "at_war", "coast"]
	var blocs := {}
	for x in Game.defs.countries:
		for b in x.blocs:
			blocs[b] = true
	var more := blocs.keys()
	more.sort()
	for b in more:
		names.append("bloc:" + str(b))
	return names

static func group_text(g: String) -> String:
	var key := "god.set." + g.replace(":", ".")
	if I18n.has(key):
		return I18n.t(key)
	var kind := g.get_slice(":", 0)
	if kind in ["neighbours", "allies", "enemies"]:
		return Kit.t("god.set." + kind, {"country": _name(g.get_slice(":", 1))})
	return g.get_slice(":", 1)

static func linked(id: String, text: String) -> String:
	return "[[%s|%s]]" % [id, text]

static func _name(id: String, rich := false) -> String:
	var n := id.get_slice(":", 1)
	if id.begins_with("leader:"):
		return Kit.t("god.target.leader", {"country": _name(n, rich)})
	var part := id.get_slice(":", 2)
	match id.get_slice(":", 0):
		"heir": return Kit.t("god.target.heir", {"country": _name(n, rich)})
		"office": return "%s (%s)" % [Kit.t("office." + part), _name(n, rich)]
		"head": return Kit.t("god.target.head", {"party": part, "country": _name(n, rich)})
		"party": return "%s (%s)" % [part, _name(n, rich)]
		"group": return "%s (%s)" % [Kit.t("group." + part), _name(n, rich)]
		"largest":
			for x in Game.defs.industries:
				if x.id == part:
					return Kit.t("god.target.largest_in", {"country": _name(n, rich), "industry": I18n.pick(x.name)})
			return Kit.t("god.target.largest", {"country": _name(n, rich)})
	var full := id
	for i in Game.defs.countries.size():
		if Game.defs.countries[i].iso3 == id:
			full = "country:%d" % i
	var text := id
	if full.begins_with("country:"):
		text = Game.country_name(int(full.get_slice(":", 1)))
	elif id.begins_with("region:"):
		text = Game.region_name(int(n))
	else:
		for i in Game.defs.regions.size():
			if Game.defs.regions[i].id == id:
				return linked("region:%d" % i, Game.region_name(i)) if rich else Game.region_name(i)
		return id.get_slice("|", 0 if I18n.lang == "pl" else 1) if id.contains("|") else id
	return linked(full, text) if rich else text

static func params_text(action: String, params: Dictionary, rich := false) -> String:
	var out: Array[String] = []
	for p in Game.action_def(action).get("params", []):
		if p.id == "target" or not params.has(p.id) or params[p.id] == null:
			continue
		out.append("%s: %s" % [Kit.t("param.%s.%s" % [action, p.id]), value_text(action, p, params[p.id], rich)])
	return " · ".join(out)

static func value_text(action: String, p: Dictionary, v: Variant, rich := false) -> String:
	match p.type:
		"choice":
			return Kit.option_text(action, p.id, str(v))
		"number":
			if p.unit in ["money", "musd", "private"]:
				return I18n.local(float(v) / (1e6 if p.unit == "private" else 1.0), Draft.lead())
			if p.unit in ["share", "gdp", "level"]:
				return I18n.percent(float(v), 0)
			var unit := "unit.field." + str(p.unit)
			return I18n.num(float(v), 0 if float(v) == floorf(float(v)) else 2) + (" " + Kit.t(unit) if I18n.has(unit) else "")
		"bool":
			return Kit.t("god.yes" if v else "god.no")
		"good":
			for g in Game.defs.goods:
				if g.id == v:
					return I18n.pick(g.name)
		"industry":
			for g in Game.defs.industries:
				if g.id == v:
					return I18n.pick(g.name)
		"policy":
			for g in Game.defs.policies:
				if g.id == v:
					return g.name_pl if I18n.lang == "pl" else g.name_en
		"country", "region":
			return target_text(str(v) if v is String else "%s:%d" % [p.type, int(v)], rich)
		"law":
			return Kit.t("scenario.ops", {"n": v.size() if v is Array else 1})
	if p.id == "tech":
		return Kit.t("tech.break." + str(v))
	return target_text(v, rich) if v is Dictionary else _name(str(v), rich)
