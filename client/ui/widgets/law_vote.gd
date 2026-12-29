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
		add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	var f: Dictionary = r.result
	if Look.look == "d":
		DraftPage.sheet(self, f)
		return
	var name := LineEdit.new()
	name.text = str(draft.get("title", ""))
	name.placeholder_text = Kit.t("param.title")
	add_child(name)
	for c in f.changes:
		add_child(Kit.para("• " + str(c)))
	var gdp: float = f.budget
	add_child(Kit.flow([
		Kit.stat(Kit.t("ui.chance"), I18n.percent(f.forecast.chance, 0), Look.score(f.forecast.chance * 2 - 1)),
		Kit.stat(Kit.t("ui.budget_effect"), I18n.local(gdp), Look.score(signf(gdp))),
		Kit.stat(Kit.t("ui.cost.capital"), I18n.num(f.cost, 0)),
	], 24))
	add_child(StatutePage.vote(f.forecast) if Look.look == "d" else forecast_view(f.forecast))
	add_child(exposure_view(f.exposure))
	var send := func(action: String) -> void:
		var out: Dictionary = await Game.act(action, {"title": name.text, "text": draft.get("text", ""), "ops": f.ops})
		if out.ok and is_inside_tree():
			for b in get_children():
				b.queue_free()
			add_child(Kit.para(Kit.t("ui.law.sent"), 15, Look.GREEN))
	var buttons := Kit.flow([Kit.button(Kit.t("ui.law.submit"), func() -> void: send.call("politics.bill"), true)], 8)
	if f.decree != null:
		buttons.add_child(Kit.button(Kit.t("ui.law.decree", {"cost": I18n.num(f.decree, 0)}), func() -> void: send.call("politics.decree")))
	if Game.can_act() and Game.sees(Game.me()):
		add_child(buttons)

static func forecast_view(f: Dictionary, bill := -1) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.text(Kit.t("ui.vote_forecast", {"yes": int(f.yes), "needed": int(f.needed)}), 15, Look.TEXT_DIM))
	for p in f.parties:
		var why := ", ".join(p.reasons.slice(0, 3).map(func(r: Dictionary) -> String: return "%s (%s)" % [r.text, Kit.signed(r.value)]))
		var line := Kit.row([Panels.party_tag(p.party), Kit.para(why, 13, Look.TEXT_DIM), Kit.number("%d/%d" % [int(p.yes), int(p.seats)], Look.score(1.0 if p["for"] else -1.0))])
		line.get_child(0).custom_minimum_size.x = 86
		c.add_child(line)
	for r in f.rebels.slice(0, 6):
		c.add_child(_voter(r, bill))
	if f.rebels.size() > 6:
		c.add_child(Kit.dim(Kit.t("powers.more_rebels", {"n": f.rebels.size() - 6}), 13))
	if f.get("upper") != null:
		var u: Dictionary = f.upper
		c.add_child(Kit.row([Kit.wide(Kit.text(u.name, 15, Look.TEXT, Look.ui_bold)), Kit.number("%d/%d" % [int(u.yes), int(u.needed)], Look.GREEN if u.passes else Look.RED)]))
		if not u.passes:
			c.add_child(Kit.para(Kit.t("powers.upper_final" if u.final else "powers.upper_overturn", {"n": int(u.overturn)}), 13, Look.TEXT_DIM))
			for r in u.rebels.filter(func(x: Dictionary) -> bool: return not x.yes).slice(0, 5):
				c.add_child(_voter(r, bill))
	if f.get("president") != null:
		var s: Dictionary = f.president
		var who: Control = Kit.entity(str(s.person.id), s.person.name, 15) if s.person != null else Kit.text(Kit.t("tab.president"), 15)
		c.add_child(Kit.row([Kit.wide(who), Kit.text(Kit.t("powers.will_sign" if s.signs else "powers.will_veto"), 14, Look.GREEN if s.signs else Look.RED)]))
		if not s.signs:
			c.add_child(Kit.reasons(s.reasons))
			if bill >= 0 and Game.can_act():
				c.add_child(Kit.flow([Panels.act("politics.sign_deal", {"bill": bill}, Kit.t("powers.make_offer"))], 6))
	return c

static func exposure_view(list: Array) -> Control:
	var c := Kit.col(4)
	if list.is_empty():
		return c
	c.add_child(Kit.text(Kit.t("ui.exposure"), 15, Look.TEXT_DIM))
	for x in list.slice(0, 12):
		c.add_child(Kit.row([Kit.wide(Kit.entity(x.ref, x.name, 15)), Kit.wide(Kit.text(x.text, 13, Look.TEXT_DIM)), Kit.signed_bar(x.magnitude, 80)]))
	return c

static func _voter(r: Dictionary, bill: int) -> Control:
	var id: String = r.person.id if r.person.id is String else "person:%d" % int(r.person.id)
	var line := Kit.row([Kit.wide(Kit.entity(id, r.person.name, 14)), Kit.text(r.text, 13, Look.TEXT_DIM)])
	if bill >= 0 and not r.yes and Game.can_act():
		line.add_child(Panels.act("people.deal", {"person": id, "demand": "vote", "matter": "bill:%d" % bill}, Kit.t("powers.persuade")))
	line.add_child(Kit.number("+" if r.yes else "−", Look.score(1.0 if r.yes else -1.0)))
	return line
