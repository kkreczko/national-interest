class_name ScenarioSheet
extends VBoxContainer

signal closed
var scenario := {}

static func create(s: Dictionary) -> ScenarioSheet:
	var x := ScenarioSheet.new()
	x.scenario = s
	return x

static func facts(s: Dictionary, steps := -1, moments := -1) -> Control:
	var c := Kit.col(8)
	c.add_child(Kit.para(I18n.pick(s.about), 15))
	if s.get("limits") is Dictionary and I18n.pick(s.limits) != "":
		c.add_child(Kit.text(Kit.t("scenario.field.limits"), 14, Look.TEXT_DIM))
		c.add_child(Kit.para(I18n.pick(s.limits), 14, Look.AMBER))
	var line: Array[String] = [Kit.t("start.%d" % int(s.start)), Kit.t("scenario.observer_mode") if s.get("country") == null else Kit.t("scenario.you_lead", {"who": GodPlan.target_text(str(s.country))})]
	if steps >= 0:
		line.append(Kit.t("scenario.count", {"steps": steps, "moments": moments}))
	c.add_child(Kit.dim(" · ".join(line), 14))
	if str(s.get("author", "")) != "":
		c.add_child(Kit.dim(Kit.t("scenario.by_author", {"who": s.author}), 14))
	for url in s.get("sources", []):
		c.add_child(Kit.dim(str(url), 12))
	return c

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	add_child(Kit.para(I18n.pick(scenario.name), 24, Look.TEXT, Look.caps_bold))
	add_child(facts(scenario, scenario.steps.size(), scenario.get("timeline", []).size()))
	add_child(Kit.heading(Kit.t("scenario.steps")))
	_steps(scenario.steps)
	for m in scenario.get("timeline", []):
		add_child(Kit.para(Draft.when(m), 15, Look.TEXT, Look.ui_bold))
		_steps(m.steps)
	add_child(Kit.flow([
		Kit.button(Kit.t("scenario.keep_mine"), _keep, true),
		Kit.button(Kit.t("scenario.play"), func() -> void: ScenarioShare.play(scenario, 3)),
		Kit.button(Kit.t("scenario.open_editor"), func() -> void: ScenarioList.edit(scenario, "")),
		Kit.button(Kit.t("ui.cancel"), func() -> void: closed.emit())], 8))

func _steps(list: Array) -> void:
	for i in list.size():
		var about := Draft.about(list[i])
		add_child(Kit.para("%d. %s%s" % [i + 1, Draft.title(list[i]), "" if about == "" else " — " + about], 14, Look.TEXT_DIM))

func _keep() -> void:
	var r: Dictionary = await Net.ask("scenario.save", {"scenario": scenario})
	Game.notice.emit(Kit.t("scenario.saved") if r.ok else r.error, not r.ok)
	if r.ok:
		get_tree().call_group("scenario_list", "refresh", str(r.result.id))
		closed.emit()
