class_name LawVote
extends VBoxContainer

var draft := {}

static func create(d: Dictionary) -> LawVote:
	var v := LawVote.new()
	v.draft = d
	return v

func _ready() -> void:
	add_theme_constant_override("separation", 8)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var r: Dictionary = await Net.ask("politics.forecast", {"ops": draft.ops, "country": Game.me()})
	if not is_inside_tree():
		return
	if not r.ok:
		add_child(Kit.para(r.error, 15, Look.OCHRE))
		return
	var f: Dictionary = r.result
	var name := LineEdit.new()
	name.text = str(draft.get("title", ""))
	name.placeholder_text = Kit.t("param.title")
	add_child(name)
	for c in f.changes:
		add_child(Kit.para("• " + str(c)))
	var gdp: float = f.budget
	add_child(Kit.flow([
		Kit.stat(Kit.t("ui.chance"), I18n.percent(f.forecast.chance, 0), Look.score(f.forecast.chance * 2 - 1)),
		Kit.stat(Kit.t("ui.budget_effect"), I18n.money(gdp, Panels.currency(Game.me())), Look.score(signf(gdp))),
		Kit.stat(Kit.t("ui.cost.capital"), I18n.num(f.cost, 0)),
	], 24))
	add_child(forecast_view(f.forecast))
	add_child(exposure_view(f.exposure))
	var send := func(action: String) -> void:
		var out: Dictionary = await Game.act(action, {"title": name.text, "text": draft.get("text", ""), "ops": f.ops})
		if out.ok and is_inside_tree():
			for b in get_children():
				b.queue_free()
			add_child(Kit.para(Kit.t("ui.law.sent"), 15, Look.MOSS.lightened(0.3)))
	var buttons := Kit.flow([Kit.button(Kit.t("ui.law.submit"), func() -> void: send.call("politics.bill"), true)], 8)
	if f.decree != null:
		buttons.add_child(Kit.button(Kit.t("ui.law.decree", {"cost": I18n.num(f.decree, 0)}), func() -> void: send.call("politics.decree")))
	if Game.can_act() and Game.sees(Game.me()):
		add_child(buttons)

static func forecast_view(f: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.text(Kit.t("ui.vote_forecast", {"yes": int(f.yes), "needed": int(f.needed)}), 15, Look.CHALK_DIM))
	for p in f.parties:
		var why := ", ".join(p.reasons.slice(0, 3).map(func(r: Dictionary) -> String: return "%s (%s)" % [r.text, Kit.signed(r.value)]))
		var line := Kit.row([Panels.party_tag(p.party), Kit.para(why, 13, Look.CHALK_DIM), Kit.number("%d/%d" % [int(p.yes), int(p.seats)], Look.score(1.0 if p["for"] else -1.0))])
		line.get_child(0).custom_minimum_size.x = 86
		c.add_child(line)
	for r in f.rebels.slice(0, 6):
		c.add_child(Kit.row([Kit.wide(Kit.entity("person:%d" % int(r.person.id), r.person.name, 14)), Kit.text(r.text, 13, Look.CHALK_DIM), Kit.number("+" if r.yes else "−", Look.score(1.0 if r.yes else -1.0))]))
	return c

static func exposure_view(list: Array) -> Control:
	var c := Kit.col(4)
	if list.is_empty():
		return c
	c.add_child(Kit.text(Kit.t("ui.exposure"), 15, Look.CHALK_DIM))
	for x in list.slice(0, 12):
		c.add_child(Kit.row([Kit.wide(Kit.entity(x.ref, x.name, 15)), Kit.wide(Kit.text(x.text, 13, Look.CHALK_DIM)), Kit.signed_bar(x.magnitude, 80)]))
	return c
