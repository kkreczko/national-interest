class_name DraftPage
extends RefCounted

const FELT := 8

static func fill(p: PanelBase) -> void:
	p.add(Kit.para(Kit.t("ui.law.about"), 18, Look.TEXT, Look.ui_medium))
	var text := field(Kit.t("ui.law.placeholder"), str(p._draft.get("text", "")), 120)
	p.add(text)
	var out := Kit.col(14)
	p.offer([{"id": "", "title": Kit.t("ui.law.interpret"), "text": Kit.t("shell.draft.reads"), "main": true, "run": func() -> void: p._interpret(text.text, out)}, Cards.skip(Kit.button(Kit.t("shell.draft.pick"), func() -> void: Game.open_panel.emit("law", {"tab": "policies"})))])
	p.add(out)
	if p.args.has("ops"):
		p._draft = {"title": str(p.args.get("title", "")), "text": "", "ops": p.args.ops, "changes": []}
		p.args.erase("ops")
	if Asking.law.running:
		text.text = Asking.law.said
		p._follow(out)
	elif p._draft.has("ops"):
		read(p, out)
	elif p.args.has("text"):
		text.text = p.args.text
		p._interpret(text.text, out)
	elif not Asking.law.kept.is_empty():
		text.text = Asking.law.kept.text
		p._take(out)

static func field(hint: String, now: String, tall: float) -> TextEdit:
	var t := TextEdit.new()
	t.custom_minimum_size.y = tall
	t.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
	t.placeholder_text = hint
	t.text = now
	t.add_theme_font_size_override("font_size", Look.sized(17))
	return t

static func read(p: PanelBase, out: VBoxContainer) -> void:
	var d: Dictionary = p._draft
	out.add_child(Kit.line())
	if d.get("explanation", "") != "":
		out.add_child(Kit.para(d.explanation, 16))
	if d.get("note", "") != "":
		out.add_child(Kit.dim(d.note, 13))
	for u in d.get("unsupported", []):
		out.add_child(refused(Kit.t("ui.law.unsupported", {"what": str(u)})))
	var steps: Array = d.get("actions", [])
	if d.ops.is_empty() and steps.is_empty():
		out.add_child(refused(Kit.t("ui.law.nothing")))
		return
	if not steps.is_empty():
		out.add_child(Kit.heading(Kit.t("ui.law.decisions")))
		out.add_child(Kit.dim(Kit.t("ui.law.decisions.about"), 14))
		for i in steps.size():
			out.add_child(step(p, steps[i], "step:%d" % i))
	if not d.ops.is_empty():
		var v := LawVote.create(d)
		v.host = p
		out.add_child(v)

static func refused(words: String) -> Control:
	var s := Sign.of("close", 14, Look.fill(Look.RED))
	s.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	return Kit.row([s, Kit.wide(Kit.para(words, 15))], 10)

static func change(words: String) -> Control:
	var s := Sign.of("onward", 14, Book.ink("state"))
	return Kit.row([s, Kit.wide(Cards.skip(Kit.para(Poster.capital(words), 17, Look.TEXT, Look.ui_medium)))], 10)

static func outcome(x: Dictionary) -> Control:
	var c := Kit.col(6)
	c.add_child(Kit.para(str(x.note), 13, Look.TEXT_DIM))
	for side: Array in [["effects", "shell.draft.effects"], ["groups", "shell.draft.groups"]]:
		var list: Array = StatutePage.reasons(x.get(side[0], []).map(func(e: Dictionary) -> Dictionary: return {"text": e.name, "value": e.value}))
		if not list.is_empty():
			c.add_child(Kit.text(Kit.t(side[1]), 13, Look.TEXT, Look.ui_bold))
			c.add_child(Cards.skip(Poster.facts(list, 2)))
	var pad := MarginContainer.new()
	pad.add_theme_constant_override("margin_left", 24)
	pad.add_child(c)
	return pad

static func step(p: PanelBase, a: Dictionary, key: String) -> Control:
	var c := Kit.col(4)
	var where := Programme._where(a.params)
	var label: String = str(a.name) + ("" if where == "" else ": " + where)
	var later: bool = str(a.when) == "refused"
	var line := Kit.flow([], 10)
	if later:
		line.add_child(Kit.dim(Kit.t("programme.if_refused"), 14))
	if a.available:
		line.add_child(Kit.para(Poster.capital(label), 15, Look.TEXT, Look.ui_medium))
	else:
		line.add_child(Kit.dim(Kit.t("programme.unavailable", {"what": label}), 14))
	c.add_child(line)
	if a.problem != null and not later:
		c.add_child(refused(I18n.error(str(a.problem))))
	return p.pick(c, key, label, [Panels.act(a.action, a.params, label)] if a.available and Game.can_act() else [])

static func sheet(v: LawVote, f: Dictionary) -> void:
	var draft: Dictionary = v.draft
	var ink := Book.ink("state")
	var name := LineEdit.new()
	name.text = str(draft.get("title", ""))
	name.placeholder_text = Kit.t("param.title")
	v.add_theme_constant_override("separation", 14)
	v.add_child(name)
	var list := Kit.col(6)
	var parts: Array = f.get("parts", [])
	for i in f.changes.size():
		list.add_child(change(str(f.changes[i])))
		if i < parts.size():
			list.add_child(outcome(parts[i]))
	if f.get("constitutional", false):
		list.add_child(Kit.row([Sign.of("scales", 16, Look.TEXT_DIM), Kit.wide(Kit.para(Kit.t("programme.constitutional"), 14, Look.TEXT_DIM))], 10))
	if f.get("rollout") != null and (int(f.rollout.months) > 0 or float(f.rollout.ceiling) < 0.97):
		var way: Dictionary = f.rollout
		var words := I18n.count("shell.draft.months", int(way.months), {"n": int(way.months)}) if int(way.months) > 0 else ""
		if float(way.ceiling) < 0.97:
			words += (" " if words != "" else "") + Kit.t("shell.draft.ceiling", {"n": I18n.percent(way.ceiling, 0)})
		list.add_child(Cards.skip(Kit.row([Sign.of("paper", 16, Look.TEXT_DIM), Kit.wide(Kit.para(words, 14, Look.TEXT_DIM))], 10)))
	v.add_child(list)
	var chance := float(f.forecast.chance)
	v.add_child(Cards.skip(Poster.lead(I18n.percent(chance, 0), Kit.t("shell.draft.chance"))))
	v.add_child(Cards.skip(ScaleBar.of([[chance, ink]], 1.0, [0.5], 14.0)))
	v.add_child(hurdles(f.forecast))
	if not f.get("felt", []).is_empty():
		v.add_child(Kit.heading(Kit.t("ui.mandate.felt"), "partner_case"))
		v.add_child(MandatePage.felt(f.felt))
	v.add_child(Cards.skip(Poster.facts([
		Poster.fact(I18n.num(f.cost, 0), Kit.t("shell.draft.capital")),
		Poster.fact(I18n.num(f.decree_capital, 0) if f.decree != null else "–", Kit.t("shell.draft.decree" if f.decree != null else "shell.draft.no_decree")),
	], 2)))
	if f.decree != null and float(f.decree) > 0.0:
		v.add_child(Cards.skip(Kit.row([Sign.of("scales", 16, Look.TEXT_DIM), Kit.wide(Kit.para(Kit.t("shell.draft.bypass", {"n": I18n.percent(f.decree, 1)}), 14, Look.TEXT_DIM))], 10)))
	for way in ["law", "decree"]:
		var why: Variant = f.get("court", {}).get(way)
		if why != null:
			v.add_child(Cards.skip(Kit.row([Sign.of("scales", 16, Look.TEXT_DIM), Kit.wide(Kit.para(Kit.t("shell.draft.court." + way, {"why": ", ".join(PackedStringArray(why))}), 14, Look.TEXT_DIM))], 10)))
	v.add_child(Expect.of({"ops": f.ops}))
	if Game.can_act() and Game.sees(Game.me()):
		var send := func(action: String) -> void:
			var out: Dictionary = await Game.act(action, {"title": name.text, "text": draft.get("text", ""), "ops": f.ops})
			if out.ok and Asking.law.kept.get("text", "") == draft.get("text", ""):
				Asking.law.kept = {}
			if out.ok and v.is_inside_tree():
				Kit.clear(v)
				if v.host:
					v.host.withdraw(Kit.t("shell.draft.this"))
				v.add_child(Kit.row([Sign.of("stamp", 30, Look.GREEN), Kit.wide(Kit.para(Kit.t("ui.law.sent"), 16, Look.TEXT, Look.ui_medium))], 12))
		var buttons: Array = [Deed.main(Cards.attach(Kit.button(Kit.t("ui.law.submit"), func() -> void: send.call("politics.bill")), "action.politics.bill"))] if v.host else [Cards.attach(Kit.button(Kit.t("ui.law.submit"), func() -> void: send.call("politics.bill"), true), "action.politics.bill")]
		if f.decree != null:
			buttons.append(Cards.attach(Kit.button(Kit.t("shell.draft.issue"), func() -> void: send.call("politics.decree")), "action.politics.decree"))
		if v.host:
			v.host.withdraw(Kit.t("shell.draft.this"))
			v.host.offer(buttons, Kit.t("shell.draft.this"), true)
		else:
			v.add_child(Poster.actions(buttons))
	v.add_child(Kit.heading(Kit.t("shell.draft.vote")))
	v.add_child(StatutePage.vote(f.forecast))
	var who := felt(f.exposure)
	if who != null:
		v.add_child(Kit.heading(Kit.t("ui.exposure")))
		v.add_child(who)

static func hurdles(f: Dictionary) -> Control:
	var list: Array = [[int(f.yes) >= int(f.needed), Kit.t("shell.draft.house", {"yes": int(f.yes), "n": int(f.needed)})]]
	if f.get("upper") != null:
		list.append([f.upper.passes, "%s: %s" % [f.upper.name, Kit.t("shell.draft.tally", {"yes": int(f.upper.yes), "n": int(f.upper.needed)})]])
	if f.get("president") != null:
		var signs: bool = f.president.signs
		list.append([signs, Kit.t("shell.draft.signs") if signs else Kit.t("shell.draft.veto", {"n": int(f.override_needed)})])
	var c := Kit.col(5)
	for x: Array in list:
		c.add_child(Kit.row([Sign.of("plus" if x[0] else "minus", 14, Look.GREEN if x[0] else Look.fill(Look.RED)), Kit.wide(Kit.para(x[1], 15))], 10))
	return Cards.skip(c)

static func felt(list: Array) -> Control:
	if list.is_empty():
		return null
	var c := Kit.col(7)
	var reach := Pull.most(list.map(func(x: Dictionary) -> float: return float(x.magnitude)))
	for x in list.slice(0, FELT):
		var words := Kit.col(-2)
		words.add_child(Kit.entity(str(x.ref), str(x.name), 15))
		words.add_child(Kit.para(Poster.capital(str(x.text)), 13, Look.TEXT_DIM))
		var bar := Cards.skip(Pull.of(float(x.magnitude), reach))
		bar.custom_minimum_size.x = 150
		bar.size_flags_horizontal = Control.SIZE_FILL
		c.add_child(Kit.row([Kit.wide(words), bar], 14))
	return c

static func point(own: Programme, i: int, p: Dictionary) -> Control:
	var c := Kit.col(8)
	var able := possible(p)
	var acts: Array = []
	var number := Kit.text(str(i + 1), Look.scale("lead", 30), Look.TEXT if able else Look.TEXT_DIM, Look.hero)
	number.custom_minimum_size.x = 44
	number.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	c.add_child(Kit.para(str(p.text), 16, Look.TEXT, Look.ui_medium))
	for x in p.changes:
		var s := Sign.of("paper", 14, Look.TEXT_DIM)
		c.add_child(Kit.row([s, Kit.wide(Kit.para(Poster.capital(str(x)), 14))], 10))
	for x in p.unsupported:
		c.add_child(refused(Kit.t("ui.law.unsupported", {"what": str(x)})))
	if p.laws.is_empty() and p.actions.is_empty() and p.unsupported.is_empty():
		c.add_child(refused(Kit.t("ui.law.nothing")))
	if p.problem != null and str(p.problem) != "":
		c.add_child(refused(I18n.error(str(p.problem))))
	if p.constitutional and not p.laws.is_empty():
		c.add_child(Kit.row([Sign.of("scales", 16, Look.TEXT_DIM), Kit.wide(Kit.para(Kit.t("programme.constitutional"), 14, Look.TEXT_DIM))], 10))
	if not p.laws.is_empty():
		var key := "law:%d" % i
		var sent: bool = Programme._status.has(key)
		if sent:
			var ok: bool = Programme._status[key].ok
			c.add_child(Kit.row([Sign.of("stamp" if ok else "close", 18, Look.GREEN if ok else Look.fill(Look.RED)), Kit.wide(Kit.para(str(Programme._status[key].text), 15))], 10))
		var box := Kit.col(10)
		if Game.can_act() and not (sent and Programme._status[key].ok):
			acts.append(Cards.attach(Kit.button(Kit.t("programme.submit"), func() -> void: own._submit(i)), "action.politics.bill"))
		c.add_child(Poster.actions([Cards.skip(Kit.button(Kit.t("programme.forecast"), func() -> void:
			if box.get_child_count() > 0:
				Kit.clear(box)
			else:
				box.add_child(LawVote.create({"text": p.text, "title": p.title, "ops": p.laws, "changes": []}))))]))
		c.add_child(box)
	for k in p.actions.size():
		c.add_child(step(own.panel, p.actions[k], "point:%d/%d" % [i, k]))
	return own.panel.pick(Kit.row([Cards.skip(number), Kit.wide(c)], 6), "point:%d" % i, "%d. %s" % [i + 1, p.text], acts)

static func possible(p: Dictionary) -> bool:
	return not p.laws.is_empty() or p.actions.any(func(a: Dictionary) -> bool: return a.available)

static func plan(own: Programme, out: VBoxContainer, plan_of: Dictionary, next: int) -> void:
	var points: Array = plan_of.points
	var ready: int = points.filter(possible).size()
	out.add_theme_constant_override("separation", 14)
	out.add_child(Kit.line())
	if plan_of.title != null:
		out.add_child(Kit.para(str(plan_of.title), 20, Look.TEXT, Look.ui_bold))
	out.add_child(Cards.skip(Poster.lead("%d / %d" % [ready, points.size()], Kit.t("shell.programme.lead"))))
	out.add_child(Cards.skip(Count.of([["paper", Book.ink("state"), ready], ["paper", Look.RULE, points.size() - ready]], 24.0)))
	own.panel.unpick("point:")
	own.panel.withdraw(Kit.t("tab.programme"))
	if Game.can_act() and next >= 0:
		own.panel.offer([Deed.main(Cards.attach(Kit.button(Kit.t("programme.submit_all"), own._submit_all), "action.politics.bill"))], Kit.t("tab.programme"), true)
	for i in points.size():
		out.add_child(Kit.line())
		out.add_child(point(own, i, points[i]))

static func decreed(run: Dictionary) -> Control:
	var c := Kit.col(10)
	c.add_child(Kit.heading(Kit.t("programme." + str(run.id))))
	c.add_child(Kit.dim(Kit.t("programme.decreed"), 14))
	for i in run.report.size():
		var p: Dictionary = run.report[i]
		c.add_child(Kit.para("%d. %s" % [i + 1, p.text], 15, Look.TEXT, Look.ui_bold))
		for x in p.done:
			var what := ""
			if x.has("law"):
				what = "; ".join(PackedStringArray((x.law if x.law is Array else []).map(func(y: Variant) -> String: return str(y))))
			else:
				var where := Programme._where(x.params if x.params is Dictionary else {})
				what = str(x.get("name", x.action)) + ("" if where == "" else ": " + where)
			what = Poster.capital(what)
			if x.has("error"):
				c.add_child(refused("%s. %s" % [what, I18n.error(str(x.error))]))
			else:
				c.add_child(Kit.row([Sign.of("stamp", 15, Look.GREEN), Kit.wide(Cards.skip(Kit.para(what + ("" if not x.has("result") else ". " + str(x.result)), 14)))], 10))
		for x in (p.lost if p.lost is Array else []):
			c.add_child(refused(Kit.t("ui.law.unsupported", {"what": str(x)})))
		if p.done.is_empty():
			c.add_child(refused(Kit.t("ui.law.nothing")))
	for x in run.later:
		c.add_child(Kit.dim("%s %s" % [Kit.t("programme.if_refused"), str(x.get("name", x.action))], 14))
	for x in run.after:
		c.add_child(refused(Kit.t("programme.after", {"what": str(x)})))
	return c
