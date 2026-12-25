class_name Draft
extends RefCounted

const FIRST := -1
static var now := {}
static var saved_as := ""
static var recording := false
static var into := FIRST
static var editing := {}
static var report := {}
static var actions: Array = []
static var figures: Array = []
static var regimes: Array = []
static var changed := false

static func words() -> Dictionary:
	return {"pl": "", "en": ""}

static func blank(year: int) -> Dictionary:
	return {"format": 1, "kind": "scenario", "name": words(), "about": words(), "limits": words(), "author": "", "sources": [], "start": year, "seed": null, "country": null, "steps": [], "timeline": []}

static func open(scenario: Dictionary, id := "") -> void:
	now = blank(int(scenario.get("start", Game.defs.start))).merged(scenario.duplicate(true), true)
	saved_as = id
	recording = false
	into = FIRST
	editing = {}
	report = {}
	changed = false

static func ready() -> void:
	if now.is_empty():
		open(blank(int(Game.status.get("meta", {}).get("start", Game.defs.start))))
	if actions.is_empty():
		var r: Dictionary = await Net.ask("scenario.actions")
		if r.ok:
			actions = r.result.actions
			figures = r.result.figures
			regimes = r.result.regimes

static func steps(at: int) -> Array:
	return now.steps if at < 0 or at >= now.timeline.size() else now.timeline[at].steps

static func touch() -> void:
	changed = true
	report = {}
	Engine.get_main_loop().call_group("draft", "redraw")

static func put(step: Dictionary) -> void:
	if editing.is_empty():
		steps(into).append(step)
	else:
		var list := steps(int(editing.at))
		if int(editing.index) < list.size():
			step.note = list[int(editing.index)].get("note", words())
			if list[int(editing.index)].get("pin", false):
				step.pin = true
			list[int(editing.index)] = step
		editing = {}
	touch()

static func lead() -> int:
	return state(str(now.country)) if now.get("country") != null else -1

static func state(key: String) -> int:
	if key.begins_with("country:"):
		return int(key.get_slice(":", 1))
	return Game.defs.countries.find_custom(func(c: Dictionary) -> bool: return c.iso3 == key or c.name.pl == key or c.name.en == key)

static func region(key: String) -> int:
	if key.begins_with("region:"):
		return int(key.get_slice(":", 1))
	return Game.defs.regions.find_custom(func(r: Dictionary) -> bool: return r.id == key or r.name.pl == key or r.name.en == key)

static func record(step: Variant) -> void:
	if not recording:
		return
	if not step is Dictionary:
		Game.notice.emit(Kit.t("scenario.not_recorded"), true)
		return
	var past := Game.date() - int(now.start) * 12
	if step.get("by") != null and now.country != null and str(step.by) == str(now.country):
		step.erase("by")
	if past <= 0:
		now.steps.append(step)
	else:
		var at: int = now.timeline.find_custom(func(m: Dictionary) -> bool: return int(m.get("after", 0)) == past and m.get("when", []).is_empty())
		if at < 0:
			now.timeline.append({"after": past, "steps": [step]})
		else:
			now.timeline[at].steps.append(step)
	touch()

static func title(step: Dictionary) -> String:
	if step.get("law") != null:
		return I18n.pick(step.law) if I18n.pick(step.law) != "" else str(step.law.get("pl", ""))
	return Game.action_text(str(step.get("do", "")))

static func about(step: Dictionary) -> String:
	var out: Array[String] = []
	var id := str(step.get("do", ""))
	var with: Dictionary = step.get("with", {}) if step.get("with") is Dictionary else {}
	if id.begins_with("god."):
		if with.has("target"):
			out.append(GodPlan.target_text(with.target))
	else:
		out.append(Kit.t("scenario.by", {"who": GodPlan.target_text(step.by) if step.get("by") != null else Kit.t("scenario.led")}))
	var how := GodPlan.params_text(id, with) if id != "" else ""
	if how != "":
		out.append(how)
	return " · ".join(out)

static func when(m: Dictionary) -> String:
	var out: Array[String] = []
	if m.get("at") != null:
		var d := str(m.at).split("-")
		out.append(I18n.date(int(d[0]) * 12 + int(d[1]) - 1) if d.size() == 2 else str(m.at))
	if m.get("after") != null:
		out.append(Kit.t("scenario.after", {"n": int(m.after)}))
	for c in m.get("when", []):
		out.append(condition(c))
	return "; ".join(out) if not out.is_empty() else Kit.t("scenario.no_time")

static func condition(c: Dictionary) -> String:
	var whom := GodPlan.target_text(c.of) if c.get("of") != null else ""
	var on: bool = c.get("on") != false
	if c.get("figure") != null:
		var up: bool = c.get("above") != null
		return Kit.t("scenario.when.above" if up else "scenario.when.below", {"what": figure(str(c.figure)), "who": whom, "value": value(str(c.figure), float(c.above if up else c.below))})
	if c.get("event") != null:
		return Kit.t("scenario.when.event", {"what": event(str(c.event)), "who": whom if whom != "" else Kit.t("god.target.world")})
	if c.get("war") != null:
		return Kit.t("scenario.when.war" if on else "scenario.when.peace", {"a": GodPlan.target_text(str(c.war[0])), "b": GodPlan.target_text(str(c.war[1]))})
	if c.get("alive") != null:
		return Kit.t("scenario.when.alive" if on else "scenario.when.gone", {"who": GodPlan.target_text(str(c.alive))})
	return Kit.t("scenario.when.regime" if on else "scenario.when.not_regime", {"who": whom, "what": regime(str(c.get("regime", "")))})

static func share(id: String) -> bool:
	return id in GodLab.RATES

static func value(id: String, v: float) -> String:
	return I18n.percent(v) if share(id) else I18n.num(v * float(GodLab.SCALE.get(id, 1.0)), 0)

static func figure(id: String) -> String:
	return GodLab.metric(id)

static func event(id: String) -> String:
	var s := I18n.t("event.%s.title" % id)
	var clean := RegEx.create_from_string("\\{[^}]*\\}").sub(s, "…", true)
	return clean if not clean.begins_with("event.") else id

static func regime(id: String) -> String:
	return GodPlan.group_text("regime:" + id) if id in ["democratic", "other"] else Kit.t("regime." + id)

static func trouble(at: int, index: int) -> Dictionary:
	if report.is_empty():
		return {}
	var list: Array = report.steps if at < 0 else (report.moments[at].steps if at < report.moments.size() else [])
	for x in list:
		if int(x.index) == index:
			return x
	return {}
