class_name IntelPage
extends RefCounted

const Old := preload("res://ui/panels/intel.gd")
const LABEL := 172.0
const GROUPS := [["ui.agents", "agents"], ["ui.held", "held"], ["ui.watched", "watched"], ["ui.prisoners", "prisoners"]]
const KINDS := {
	"look": ["surveil", "gather", "vet", "plan", "steal_crypto", "steal_tech", "implant"],
	"win": ["source", "recruit", "turn_officer", "bribe", "blackmail", "threaten", "intimidate"],
	"words": ["fabricate", "disclose", "disinformation", "fund_party", "rouse"],
	"force": ["kidnap", "assassinate", "sabotage", "cyberattack", "support_coup", "trap", "interrogate"],
}

static func _told(c: Control, id: String, name: String, about: String, value: Variant = null, unit := "percent0", facts: Array = []) -> Control:
	return Cards.tell(c, "own.intel." + id, {"name": name, "about": about, "unit": unit, "value": {} if value == null else {"now": value}, "facts": facts})

static func _bar(v: float, color: Color, wide := 0.0, marks: Array = []) -> Control:
	var b := ScaleBar.of([[v, color]], 1.0, marks, 12.0)
	return b if wide <= 0.0 else Poster.hold(b, wide)

static func _share(id: String, label: String, about: String, v: float, color: Color, digits := 0) -> Control:
	var line := Poster.line(Poster.capital(label), ScaleBar.of([[v, color]], 1.0, [], 14.0), I18n.percent(v, digits))
	line.get_child(0).custom_minimum_size.x = LABEL
	return _told(line, id, Poster.capital(label), about, v, "percent0" if digits == 0 else "percent")

static func services(p: PanelBase) -> void:
	var s: Variant = await p.get_data("people.services")
	if s == null:
		return
	var ink := Book.ink("world")
	p.add(Poster.facts([Poster.fact(I18n.num(s.points, 0), Poster.capital(Kit.t("ui.cost.covert")), "covert"), Poster.fact("+" + I18n.num(s.points_gain * (0.5 + 0.5 * s.loyalty), 1), Poster.capital(Kit.t("ui.per_month")), "covert_gain"), Poster.fact(I18n.num(s.teams_free, 0), Poster.capital(Kit.t("shell.intel.teams", {"n": I18n.num(s.teams, 0)})), "covert_gain")], 4))
	for k: String in ["foreign", "counter", "cyber", "loyalty"]:
		p.add(_share("service." + k, Kit.t("service." + k), Kit.t("shell.intel.%s.about" % k), float(s[k]), ink if k != "loyalty" else Look.TEXT))
	p.section(Kit.t("ui.agencies"))
	for a in s.agencies:
		p.add(Kit.row([Kit.fixed(Cards.skip(Kit.text(Poster.capital(str(a.name)), 15)), 240), Kit.wide(Kit.entity(a.head.id, a.head.name)) if a.head != null else Kit.wide(Cards.skip(Kit.text(Kit.t("ui.vacant"), 15, Look.RED)))], 12))
	if not await p.breathe():
		return
	WarningsPage.reins(p, s.reins)
	WarningsPage.stations(p, s.stations)
	if not await p.breathe():
		return
	p.section(Kit.t("ui.intel_on"))
	p.add(Poster.note(Kit.t("shell.intel.known")))
	var rows: Array = []
	for x in s.intel:
		var c := int(x.country)
		var id := "on.%d" % c
		var about := Kit.t("shell.intel.known.about")
		var name := Kit.t("shell.intel.known.name", {"name": Game.country_name(c)})
		rows.append({"cells": func() -> Array: return [ForeignPage._who(c), _told(_bar(float(x.value), Look.TEXT if x.focus else ink), id, name, about, float(x.value)), _told(MarketPage.figure(I18n.percent(x.value, 0), ""), id, name, about, float(x.value))], "mine": str(p.args.get("item", "")) == "country:%d" % c, "by": [Game.country_name(c), float(x.value), float(x.value) + (2.0 if x.focus else 0.0)], "wrap": func(line: Control) -> Control: return p.pick(line, "country:%d" % c, Game.country_name(c), [Panels.act("people.focus", {"country": c, "on": not x.focus}, Kit.t("ui.unfocus") if x.focus else Kit.t("ui.focus"))] if Game.can_act() else [])})
	p.add(Ledger.of([{"name": Kit.t("ui.country")}, {"name": Kit.t("shell.intel.share"), "wide": 200.0}, {"name": "", "wide": 46.0, "figure": true, "sorts": false}], rows, 2))
	if not await p.breathe():
		return
	for g: Array in GROUPS:
		if s[g[1]].is_empty():
			continue
		p.section(Kit.t(g[0]))
		for one in s[g[1]]:
			p.add(p.pick(Panels.person_row(one), "person:%s" % str(one.id), str(one.name), [Panels.act("people.release", {"person": one.id})] if g[1] == "prisoners" and Game.can_act() else []))
	if s.secrets.is_empty():
		return
	p.section(Kit.t("ui.secrets"))
	p.add(Poster.note(Kit.t("shell.intel.secrets")))
	var list: Array = []
	for x in s.secrets:
		var weight := float(x.severity)
		var id := "secret.%s.%d" % [str(x.person).replace(":", "."), int(x.index)]
		list.append({"cells": [Kit.entity(x.person, x.name, 15), Cards.skip(Kit.para(Poster.capital(str(x.text)) + (" (" + Kit.t("shell.intel.fake") + ")" if x.fake else ""), 15)), _told(_bar(weight, Look.fill(Look.RED)), id, Kit.t("shell.intel.weight"), Kit.t("shell.intel.weight.about"), weight)], "by": [str(x.name), str(x.text), weight]})
	p.add(Ledger.of([{"name": Kit.t("shell.intel.who"), "wide": 210.0}, {"name": Kit.t("shell.intel.what")}, {"name": Kit.t("shell.intel.weight"), "wide": 110.0}], list, 2))

static func operations(p: PanelBase) -> void:
	var list: Variant = await p.get_data("people.operations")
	if list == null:
		return
	if list.is_empty():
		p.add(Poster.note(Kit.t("ui.no_operations")))
	if Game.can_act():
		p.offer([Cards.skip(Kit.button(Kit.t("tab.new_operation"), func() -> void: Game.open_panel.emit("intel", {"tab": "new_operation"})))])
	await DefencePage.holds(p)
	for o in list:
		p.add(_operation(p, o))

static func live(o: Dictionary) -> bool:
	return str(o.status).to_lower() in ["running", "preparing"]

static func _operation(p: PanelBase, o: Dictionary) -> Control:
	var c := Kit.col(8)
	var status := str(o.status).to_lower()
	c.add_child(Kit.row([Kit.wide(Cards.skip(Kit.para(Poster.capital(str(o.text)) + (": " + str(o.title) if o.title != null else ""), 18, Look.TEXT, Look.ui_bold))), Cards.skip(Kit.text(Poster.capital(Kit.t("opstatus." + status)), 15, Look.GREEN if status == "succeeded" else Look.RED if status == "failed" else Look.TEXT_DIM))], 12))
	if o.target != null:
		var id := "op.%d" % int(o.op)
		c.add_child(Kit.row([Kit.wide(Kit.entity(o.target, o.target_name)), _told(_bar(float(o.progress), Look.TEXT, 220.0), id, Kit.t("shell.intel.progress"), Kit.t("shell.intel.progress.about"), float(o.progress))], 12))
	if o.words != null:
		c.add_child(Cards.skip(Kit.para("„" + str(o.words) + "”", 15, Look.TEXT_DIM)))
	if o.note != null:
		c.add_child(Poster.note(str(o.note)))
	c.add_child(Cards.skip(Kit.text(Kit.t("ui.insiders") + ", " + Kit.t("shell.intel.insiders.bar") if not o.insiders.is_empty() else Kit.t("ui.insiders") + ": " + Kit.t("ui.insiders.none"), 14, Look.TEXT_DIM)))
	for i in o.insiders:
		var extra := Kit.col(0)
		extra.size_flags_horizontal = Control.SIZE_SHRINK_END
		extra.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		extra.alignment = BoxContainer.ALIGNMENT_CENTER
		extra.custom_minimum_size.x = 130
		if i.has("suspicion"):
			extra.add_child(_told(Kit.number(Kit.t("ui.suspicion") + " " + I18n.percent(i.suspicion, 0), Look.RED if i.suspicion > 0.4 else Look.TEXT, 14), "doubt.%d.%s" % [int(o.op), str(i.id).replace(":", ".")], Poster.capital(Kit.t("ui.suspicion")), Kit.t("shell.intel.doubt.about"), float(i.suspicion)))
		elif i.risky:
			extra.add_child(Cards.skip(Kit.text(Kit.t("ui.risky"), 13, Look.RED)))
		c.add_child(Panels.person_row(i, extra))
		if i.told != null and str(i.told) != "":
			c.add_child(Poster.note(Kit.t("ui.told") + ": " + str(i.told)))
	if o.published != null:
		c.add_child(Cards.skip(Kit.para(str(o.source.text), 15, Look.RED)))
		for q in o.source.people:
			var b := Kit.entity(q, "…")
			Panels.name_later(b, q)
			c.add_child(b)
	c.add_child(Kit.line())
	return p.pick(c, "op:%d" % int(o.op), str(o.title if o.title != null else o.text), [Panels.act("people.inform", {"op": int(o.op)}), Panels.act("people.abort", {"op": int(o.op)})] if live(o) and Game.can_act() else [])

static func start(p: PanelBase) -> void:
	p.sole = true
	p.add(Poster.note(Kit.t("ui.new_operation.about")))
	var on: bool = p.args.has("person")
	if on:
		var b := Kit.entity(p.args.person, "…", 20)
		Panels.name_later(b, p.args.person)
		p.add(b)
	for kind: String in KINDS:
		var rows: Array = []
		for id: String in KINDS[kind]:
			var d := Game.action_def("people." + id)
			if d.is_empty() or on and not d.params.any(func(q: Dictionary) -> bool: return q.id == "person"):
				continue
			var about := Kit.col(-1)
			about.add_child(Cards.skip(Kit.para(Game.action_text(d.id), 16, Look.TEXT, Look.ui_medium)))
			about.add_child(Cards.skip(Kit.para(Game.action_text(d.id, true), 14, Look.TEXT_DIM)))
			rows.append(p.pick(about, str(d.id), Game.action_text(d.id), [Panels.act(d.id, {"person": p.args.person} if on else {}, Kit.t("ui.prepare"))]))
		if rows.is_empty():
			continue
		p.section(Kit.t("shell.intel.kind." + kind))
		for r: Control in rows:
			p.add(r)

static func findings(p: PanelBase) -> void:
	var list: Variant = await p.get_data("people.findings")
	if list == null:
		return
	if list.is_empty():
		p.add(Poster.note(Kit.t("ui.no_findings")))
		return
	p.add(Poster.note(Kit.t("shell.intel.sure")))
	for i in mini(100, list.size()):
		var f: Dictionary = list[i]
		var words := Kit.col(-1)
		words.add_child(Kit.row([Kit.wide(Kit.entity(f.about, f.name)), Cards.skip(Kit.text(I18n.date(int(f.date)), 13, Look.TEXT_DIM))], 10))
		words.add_child(Cards.skip(Kit.para(str(f.text), 15)))
		var sure := Kit.row([_bar(float(f.confidence), Look.TEXT), Kit.fixed(Kit.number(I18n.percent(f.confidence, 0), Look.TEXT, 15), 44)], 8)
		sure.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		p.add(Kit.row([Kit.wide(words), Kit.fixed(_told(sure, "sure.%d" % i, Poster.capital(Kit.t("ui.confidence")), Kit.t("shell.intel.sure"), float(f.confidence)), 150)], 16))
		p.add(Kit.line())

static func _country(x: Variant) -> int:
	return int(str(x).get_slice(":", 1))

static func information(p: PanelBase) -> void:
	var d: Variant = await p.get_data("people.narratives")
	if d == null:
		return
	var ours: Variant = await p.get_data("people.campaigns")
	if ours == null:
		return
	p.add(Poster.note(Kit.t("ui.info.about")))
	var used := float(d.attention.used) / float(d.attention.limit)
	p.add(_share("attention", Kit.t("ui.info.attention"), Kit.t("shell.intel.attention.about"), used, Book.ink("world")))
	p.add(_share("trust", Kit.t("ui.info.trust"), Kit.t("shell.intel.trust.about"), float(d.trust), Look.TEXT))
	if d.has("tools") and float(d.tools.digital_loss) > 0.004:
		p.add(_share("loss", Kit.t("ui.info.digital_loss"), Kit.t("shell.intel.loss.about"), float(d.tools.digital_loss), Look.fill(Look.RED), 1))
	_mood(p, d)
	p.section(Kit.t("ui.info.stories"))
	var loud: Array = d.stories.filter(func(x: Dictionary) -> bool: return x.reach >= 0.01 or x.ours)
	if loud.is_empty():
		p.add(Poster.note(Kit.t("ui.info.none")))
	else:
		p.add(Poster.note(Kit.t("shell.intel.heads")))
	for x in loud.slice(0, 14):
		x["country"] = d.country
		p.add(_story(p, x, false))
	if d.has("tools"):
		_tools(p, d.tools)
	_campaigns(p, ours.campaigns)
	await _abroad(p)

static func _mood(p: PanelBase, d: Dictionary) -> void:
	if d.pressure == null:
		return
	var rows: Array = d.pressure.keys().filter(func(k: String) -> bool: return absf(float(d.pressure[k])) >= 0.002)
	if rows.is_empty() and d.toward.is_empty():
		return
	p.section(Kit.t("ui.info.pressure"))
	p.add(Poster.note(Kit.t("ui.info.pressure.about")))
	var most := Pull.most(rows.map(func(k: String) -> float: return float(d.pressure[k])) + d.toward.map(func(x: Dictionary) -> float: return float(x.value)))
	for k: String in rows:
		var name := Poster.capital(Kit.t("info.feel." + k))
		p.add(_told(Poster.line(name, Pull.of(float(d.pressure[k]), most, -1 if k in Old.BAD else 1), Kit.signed(d.pressure[k])), "feel." + k, name, Kit.t("shell.intel.feel.about"), float(d.pressure[k]), "signed"))
	for x in d.toward.slice(0, 5):
		var c := _country(x.country)
		var name := Kit.t("shell.intel.toward", {"name": Game.country_name(c)})
		p.add(Kit.row([Poster.hold(ForeignPage._who(c), Poster.LABEL), _told(Kit.row([Kit.wide(Pull.of(float(x.value), most)), Kit.fixed(Kit.number(Kit.signed(x.value), Look.TEXT, 18), Poster.VALUE)], 12), "toward.%d" % c, name, Kit.t("shell.intel.toward.about"), float(x.value), "signed")], 12))

static func _reach(x: Dictionary) -> Control:
	var heads := Count.exact([["man", Look.TEXT, float(x.reach) * 20.0], ["man", Look.NIGHT_RULE, 20.0 - ceilf(float(x.reach) * 20.0 - 0.05)]], 24.0, 15.0)
	heads.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var way := {"up": 1, "down": -1, "flat": 0}[x.trend] as int
	var row: Array = [Kit.wide(heads)]
	if way != 0:
		row.append(Trend.arrow(way, 0, 13.0))
	row.append(Kit.fixed(Kit.number(I18n.percent(x.reach, 0), Look.TEXT, 20), 52))
	return _told(Kit.row(row, 8), "story.%d" % int(x.id), Poster.capital(Kit.t("ui.info.reach")), Kit.t("shell.intel.reach.about"), float(x.reach), "percent0", [{"name": Kit.t("shell.intel.trend"), "text": Kit.t("ui.info.trend." + x.trend)}])

static func _story(p: PanelBase, x: Dictionary, abroad: bool) -> Control:
	var c := Kit.col(7)
	c.add_child(Cards.skip(Kit.para(str(x.name), 19, Look.TEXT, Look.ui_bold)))
	c.add_child(_reach(x))
	c.add_child(Cards.skip(Kit.para(str(x.claim), 15)))
	var bits: Array = [str(x.origin.text), Kit.t("ui.info.since") + " " + I18n.date(int(x.born))]
	if x.home != x.country:
		bits.append(Kit.t("ui.info.from", {"name": x.home_name}))
	if x.basis != null:
		bits.append(str(x.basis_name))
	if x.exposed != null:
		bits.append(Kit.t("ui.info.exposed"))
	c.add_child(Cards.skip(Kit.para(", ".join(bits), 14, Look.RED if x.origin.foreign or x.exposed != null else Look.TEXT_DIM)))
	var groups: Array = x.groups.duplicate()
	groups.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.share > b.share)
	var grid := GridContainer.new()
	grid.columns = 2
	grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	grid.add_theme_constant_override("h_separation", 22)
	for g in groups.slice(0, 6):
		var name := Kit.para(Poster.capital(str(g.name)), 14)
		var line := Kit.row([Kit.wide(name), _bar(float(g.share), Book.ink("world"), 90.0), Kit.fixed(Kit.number(I18n.percent(g.share, 0), Look.TEXT, 14), 40)], 8)
		line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		grid.add_child(_told(line, "story.%d.%s" % [int(x.id), str(g.kind)], Poster.capital(str(g.name)), Kit.t("shell.intel.group.about"), float(g.share)))
	c.add_child(grid)
	if not x.effects.is_empty():
		var chips := Kit.flow([], 18)
		for k: String in x.effects:
			var v := float(x.effects[k])
			var good := (v > 0.0) != (k in Old.BAD)
			chips.add_child(_told(Kit.row([Sign.of("plus" if v > 0.0 else "minus", 12, Look.GREEN if good else Look.fill(Look.RED)), Kit.text(Kit.t("info.feel." + k), 14), Kit.number(Kit.signed(v), Look.TEXT, 14)], 6), "story.%d.does.%s" % [int(x.id), k], Poster.capital(Kit.t("info.feel." + k)), Kit.t("shell.intel.effect.about"), v, "signed"))
		c.add_child(chips)
	var id := int(x.id)
	var acts: Array = []
	if abroad:
		acts.append(Panels.act("people.info_amplify", {"story": id, "country": _country(x.country)}))
	elif not x.reply:
		if not x.ours:
			acts.append(Panels.act("people.info_rebut", {"story": id}))
		if x.can_expose:
			acts.append(Panels.act("people.info_expose", {"story": id}))
		elif not x.origin.known:
			acts.append(Panels.act("people.info_trace", {"story": id}))
	c.add_child(Kit.line())
	return p.pick(c, "story:%d" % id, str(x.name), acts if Game.can_act() else [])

static func _tool(p: PanelBase, k: String, v: float, bad := false) -> void:
	p.add(_share("tool." + k, Kit.t("ui.info." + k), Kit.t("shell.intel.%s.about" % k), v, Look.fill(Look.RED) if bad else Book.ink("world")))

static func _tools(p: PanelBase, t: Dictionary) -> void:
	p.section(Kit.t("ui.info.tools.shield"))
	for k: Array in [["checkers", t.checkers], ["literacy", t.literacy], ["rules", t.platform_rules], ["transparency", t.media_transparency]]:
		_tool(p, k[0], maxf(0.0, float(k[1])))
	p.add(Poster.note(Kit.t("ui.info.laws")))
	p.offer([Panels.act("people.info_checkers")])
	p.section(Kit.t("ui.info.tools.voice"))
	_tool(p, "trolls", float(t.trolls))
	if t.trolls_known != null:
		p.add(Cards.skip(Kit.para(Kit.t("ui.info.trolls_known"), 15, Look.RED)))
	p.offer([Panels.act("people.info_campaign"), Panels.act("people.info_outlet"), Panels.act("people.info_trolls"), Panels.act("people.disinformation")])
	p.section(Kit.t("ui.info.tools.grip"))
	_tool(p, "block", float(t.block), true)
	if float(t.block) > 0.0:
		_tool(p, "bypass", float(t.bypass))
	if float(t.silenced) > 0.0:
		_tool(p, "silenced", float(t.silenced), true)
	for x in t.shutdowns:
		p.add(Cards.skip(Kit.para(Kit.t("ui.info.shutdown", {"name": x.name, "date": I18n.date(int(x.until))}), 15)))
	for x in t.revoked:
		p.add(Cards.skip(Kit.para(Kit.t("ui.info.revoked", {"name": x.name}), 15)))
	var acts: Array = [Panels.act("people.info_censor")]
	if float(t.block) + float(t.silenced) > 0.0 or not t.shutdowns.is_empty() or not t.revoked.is_empty():
		acts.append(Panels.act("people.info_censor", {"tool": "lift"}, Kit.option_text("people.info_censor", "tool", "lift")))
	p.offer(acts)

static func _campaigns(p: PanelBase, list: Array) -> void:
	p.section(Kit.t("ui.info.campaigns" if Game.can_act() else "ui.info.campaigns.all"))
	if list.is_empty():
		p.add(Poster.note(Kit.t("ui.info.campaigns.none")))
	for x in list.slice(0, 20):
		var c := Kit.col(6)
		c.add_child(Cards.skip(Kit.para(str(x.name), 17, Look.TEXT, Look.ui_bold)))
		c.add_child(_reach({"id": x.story, "reach": x.reach, "trend": x.trend}))
		var where: Array = [ForeignPage._who(_country(x.target))]
		if not Game.can_act():
			where = [ForeignPage._who(_country(x.actor)), Sign.of("onward", 13, Look.TEXT_DIM)] + where
		where.append(Cards.skip(Kit.text("%s, %s" % [x.mode_name, (Kit.t("ui.info.until") + " " + I18n.date(int(x.until))) if x.live else Kit.t("ui.info.over")], 14, Look.TEXT_DIM)))
		c.add_child(Kit.row(where, 12))
		if x.exposed != null:
			c.add_child(Cards.skip(Kit.text(Poster.capital(Kit.t("ui.info.exposed")) + ": " + I18n.date(int(x.exposed)), 14, Look.RED)))
		elif x.live and float(x.risk) > 0.0:
			c.add_child(_share("risk.%d" % int(x.id), Kit.t("ui.info.risk"), Kit.t("shell.intel.risk.about"), float(x.risk), Look.fill(Look.RED)))
		c.add_child(Kit.line())
		p.add(c)

static func _abroad(p: PanelBase) -> void:
	p.section(Kit.t("ui.info.abroad"))
	p.add(Poster.note(Kit.t("ui.info.abroad.about")))
	var box := Kit.col(10)
	var pick := EntityPicker.create(["country"], -1)
	pick.picked.connect(func(e: Dictionary) -> void:
		if not e.is_empty():
			_there(p, box, _country(e.id)))
	p.add(Cards.skip(pick))
	p.add(box)
	if p.args.has("country") and int(p.args.country) != Game.me():
		await _there(p, box, int(p.args.country))

static func _there(p: PanelBase, box: Control, c: int) -> void:
	var d: Variant = await p.get_data("people.narratives", {"country": c})
	if d == null or not is_instance_valid(box):
		return
	Kit.clear(box)
	box.add_child(ForeignPage._who(c, 17))
	if d.stories.is_empty():
		box.add_child(Poster.note(Kit.t("ui.info.abroad.none")))
	for x in d.stories.slice(0, 8):
		x["country"] = d.country
		box.add_child(_story(p, x, true))
