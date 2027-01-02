class_name StatutePage
extends RefCounted

const SHOWN := 40

static func _debated(b: Dictionary) -> bool:
	return str(b.stage).to_lower() == "debate"

static func bills(p: PanelBase) -> void:
	var list: Variant = await p.get_data("politics.bills")
	if list == null:
		return
	var powers: Variant = await p.get_data("politics.powers")
	var ahead := {"upper": powers != null and powers.house != null, "signature": powers != null and powers.president != null and powers.president.veto and not powers.president.leads}
	var open: Array = list.filter(_debated)
	var done: Array = list.filter(func(b: Dictionary) -> bool: return not _debated(b))
	p.add(Cards.skip(Poster.lead(str(open.size()), I18n.count("shell.bills.lead", open.size()) if not list.is_empty() else Kit.t("ui.no_bills"))))
	for b in open:
		p.add(_bill(p, b, ahead))
	if not done.is_empty():
		p.section(Kit.t("shell.bills.done"))
	for b in done.slice(0, SHOWN):
		p.add(_bill(p, b, ahead))

static func _stops(b: Dictionary, ahead: Dictionary) -> Array:
	var x: Dictionary = b.path
	var stage := str(b.stage).to_lower()
	var step := str(x.step).to_lower()
	var dead := stage in ["rejected", "withdrawn", "vetoed"]
	var out: Array = []
	var reading: Variant = x.get("reading")
	if reading != null:
		out.append({"sign": "people", "name": Kit.t("shell.route.committee"), "note": "%d : %d" % [int(reading.yes), int(reading.all) - int(reading.yes)], "state": "failed" if reading.advice == "buried" else "done"})
	var lower := "ahead"
	if x.lower != null:
		lower = "failed" if dead and step == "lower" else "done"
	elif step == "lower":
		lower = "failed" if dead else "now"
	out.append({"sign": "ballot", "name": Kit.t("shell.route.lower"), "note": "%d : %d" % [int(x.lower.yes), int(x.lower.no)] if x.lower != null else I18n.date(int(b.vote_on)) if b.vote_on != null and lower == "now" else "", "state": lower})
	if x.upper != null or step in ["upper", "delayed"]:
		var passed: bool = x.upper != null and (int(x.upper.yes) >= int(x.upper.needed) or bool(x.overturned))
		out.append({"sign": "ballot", "name": Kit.t("shell.route.upper"), "note": "%d : %d" % [int(x.upper.yes), int(x.upper.no)] if x.upper != null else "", "state": "done" if passed else "failed" if dead else "now"})
	elif ahead.upper and _debated(b):
		out.append({"sign": "ballot", "name": Kit.t("shell.route.upper"), "note": "", "state": "ahead"})
	if x.signed != null or step == "signature":
		var signed: bool = x.signed != null and bool(x.signed)
		out.append({"sign": "stamp", "name": Kit.t("shell.route.signature"), "note": Kit.t("shell.route.signed") if signed else Kit.t("stage.vetoed") if x.signed != null else "", "state": "done" if signed or stage in ["passed", "enacted"] else "failed" if dead or x.signed != null else "now"})
	elif ahead.signature and _debated(b):
		out.append({"sign": "stamp", "name": Kit.t("shell.route.signature"), "note": "", "state": "ahead"})
	out.append({"sign": "scales", "name": Kit.t("shell.route.force"), "note": "", "state": "done" if stage in ["passed", "enacted"] else "ahead"})
	return out

static func _bill(p: PanelBase, b: Dictionary, ahead: Dictionary) -> Control:
	var c := Kit.col(8)
	c.add_child(Cards.skip(Kit.para(str(b.title), 18, Look.TEXT, Look.ui_bold)))
	c.add_child(Kit.row([Kit.entity(str(b.proposer.ref), str(b.proposer.name), 14), Kit.dim("%s · %s" % [I18n.date(int(b.introduced)), Kit.t("stage." + str(b.stage).to_snake_case())], 14)], 10))
	for x in b.changes:
		c.add_child(Kit.para(Poster.capital(str(x)), 15))
	c.add_child(Cards.skip(Route.of(_stops(b, ahead))))
	if b.path.waiting:
		c.add_child(Kit.para(Poster.capital(str(b.path.step_name)), 15, Look.TEXT, Look.ui_medium))
	var note: Variant = b.path.get("reading")
	if note != null and note.advice != "passed":
		c.add_child(Kit.para(Kit.t("committees.reading." + str(note.advice), {"panel": note.name, "yes": int(note.yes), "no": int(note.all) - int(note.yes)}), 15, Look.TEXT_DIM))
	var acts: Array = []
	if b.has("chance"):
		c.add_child(Cards.skip(Poster.line(Kit.t("ui.chance"), ScaleBar.of([[float(b.chance), Book.ink("state")]], 1.0, [0.5], 14.0), I18n.percent(b.chance, 0))))
		c.add_child(Cards.skip(Kit.text(Kit.t("ui.vote_forecast", {"yes": int(b.yes), "needed": int(b.needed)}), 14, Look.TEXT_DIM)))
		var detail := Kit.col(10)
		c.add_child(Poster.actions([Cards.skip(Kit.button(Kit.t("ui.details"), func() -> void: _details(p, int(b.id), detail)))]))
		c.add_child(detail)
		if Game.can_act():
			acts = [
				Panels.act("politics.negotiate", {"bill": int(b.id)}, Kit.t("ui.negotiate")),
				Panels.act("politics.position", {"bill": int(b.id)}, Kit.t("ui.position")),
				Panels.act("politics.withdraw", {"bill": int(b.id)}, Kit.t("ui.withdraw")),
			]
	return p.pick(Kit.card(c), "bill:%d" % int(b.id), str(b.title), acts)

static func _details(p: PanelBase, id: int, box: VBoxContainer) -> void:
	if box.get_child_count() > 0:
		Kit.clear(box)
		return
	var r: Dictionary = await Net.ask("politics.bill", {"bill": id, "country": Game.me()})
	if not r.ok or not is_instance_valid(box) or not box.is_inside_tree():
		return
	var f: Dictionary = r.result.forecast
	var upper: bool = f.upper != null and str(r.result.path.step).to_lower() == "upper"
	var own: Dictionary = f.upper if upper else f
	var list: Array = own.parties.map(func(x: Dictionary) -> Dictionary: return x.party.merged({"seats": x.seats}))
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.views[0] < b.views[0])
	var c := Chamber.of(list, int(list.reduce(func(n: int, x: Dictionary) -> int: return n + int(x.seats), 0)), 0)
	box.add_child(Cards.skip(c))
	c.seat(id, "upper" if upper else "lower")
	box.add_child(Poster.note(Kit.t("shell.bills.dots")))
	box.add_child(vote(f, id, p))
	if Game.can_act():
		var hard: Array = f.parties.filter(func(x: Dictionary) -> bool: return not x["for"] and int(x.seats) > 0)
		var head := Kit.t("ui.persuade")
		p.withdraw(head)
		p.offer(hard.map(func(x: Dictionary) -> Control: return Cards.skip(Kit.button(str(x.party.name), func() -> void: p._offer(id, x.party)))), head)
	box.add_child(LawVote.exposure_view(r.result.exposure))

static func vote(f: Dictionary, bill := -1, p: PanelBase = null) -> Control:
	var c := Kit.col(8)
	var seats: int = f.parties.reduce(func(n: int, x: Dictionary) -> int: return n + int(x.seats), 0)
	c.add_child(Cards.skip(ScaleBar.of([[float(f.yes), Look.TEXT]], maxf(seats, 1.0), [float(f.needed)], 22.0, Callable(), 2)))
	c.add_child(Cards.skip(Kit.text(Kit.t("ui.vote_forecast", {"yes": int(f.yes), "needed": int(f.needed)}), 15, Look.TEXT, Look.ui_medium)))
	for x in f.parties:
		if int(x.seats) == 0:
			continue
		var why := ", ".join(x.reasons.slice(0, 2).map(func(r: Dictionary) -> String: return str(r.text)))
		var tone := AssemblyPage.tone(x.party)
		c.add_child(Kit.row([AssemblyPage.block(x.party, 14.0), Kit.fixed(Kit.term(str(x.party.short), str(x.party.ref), 15, Look.TEXT, Look.ui_bold), 46), Kit.fixed(Cards.skip(ScaleBar.of([[float(x.yes), tone]], maxf(float(x.seats), 1.0), [], 12.0)), 110), Cards.skip(Kit.fixed(Kit.number("%d / %d" % [int(x.yes), int(x.seats)], Look.TEXT, 15), 76)), Kit.wide(Kit.para(why, 13, Look.TEXT_DIM))], 10))
	for r in f.rebels.slice(0, 6):
		c.add_child(_voter(r, bill, p))
	if f.rebels.size() > 6:
		c.add_child(Kit.dim(Kit.t("powers.more_rebels", {"n": f.rebels.size() - 6}), 13))
	if f.get("upper") != null:
		var u: Dictionary = f.upper
		c.add_child(Cards.skip(Poster.line(str(u.name), ScaleBar.of([[float(u.yes), Look.TEXT if u.passes else Look.fill(Look.RED)]], maxf(float(u.seats), 1.0), [float(u.needed)], 14.0, Callable(), 2), "%d / %d" % [int(u.yes), int(u.needed)])))
		if not u.passes:
			c.add_child(Kit.para(Kit.t("powers.upper_final" if u.final else "powers.upper_overturn", {"n": int(u.overturn)}), 14, Look.TEXT_DIM))
			for r in u.rebels.filter(func(x: Dictionary) -> bool: return not x.yes).slice(0, 5):
				c.add_child(_voter(r, bill, p))
	if f.get("president") != null:
		var s: Dictionary = f.president
		var words := Kit.col(0)
		words.add_child(Kit.entity(str(s.person.id), str(s.person.name), 16) if s.person != null else Kit.text(Kit.t("tab.president"), 16))
		words.add_child(Kit.row([Sign.of("plus" if s.signs else "minus", 13, Look.GREEN if s.signs else Look.fill(Look.RED)), Kit.text(Kit.t("powers.will_sign" if s.signs else "powers.will_veto"), 15)], 7))
		var row := Kit.row([Posts.face(s.person, 48) if s.person != null else Sign.of("stamp", 36, Look.TEXT), Kit.wide(words)], 12)
		c.add_child(p.pick(row, "sign:%d" % bill, str(s.person.name) if s.person != null else Kit.t("tab.president"), [Panels.act("politics.sign_deal", {"bill": bill}, Kit.t("powers.make_offer"))]) if p != null and not s.signs and Game.can_act() else row)
		if not s.signs:
			c.add_child(Cards.skip(Poster.facts(reasons(s.reasons), 2)))
	return c

static func reasons(list: Array, times := 1.0) -> Array:
	return list.map(func(x: Dictionary) -> Variant: return Poster.reason(Poster.capital(str(x.text)), times * float(x.value))).filter(func(x: Variant) -> bool: return x != null)

static func _voter(r: Dictionary, bill: int, p: PanelBase) -> Control:
	var id: String = r.person.id if r.person.id is String else "person:%d" % int(r.person.id)
	var line := Kit.row([Sign.of("plus" if r.yes else "minus", 12, Look.GREEN if r.yes else Look.fill(Look.RED)), Kit.entity(id, str(r.person.name), 15), Kit.wide(Kit.para(str(r.text), 13, Look.TEXT_DIM))], 8)
	if p == null or r.yes or not Game.can_act():
		return line
	return p.pick(line, "%d/%s" % [bill, id], str(r.person.name), [Panels.act("people.deal", {"person": id, "demand": "vote", "matter": "bill:%d" % bill}, Kit.t("powers.persuade"))])

static func laws(p: PanelBase) -> void:
	var list: Variant = await p.get_data("politics.laws")
	if list == null:
		return
	p.add(Cards.skip(Poster.lead(str(list.size()), I18n.count("shell.laws.lead", list.size()) if not list.is_empty() else Kit.t("ui.no_laws"))))
	var asked := int(p.args.get("law", -1))
	p.args.erase("law")
	if asked >= 0:
		Did.opened[Did.key(asked)] = true
		list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return int(a.id) == asked and int(b.id) != asked)
	for l in list.slice(0, 60):
		var words := Kit.col(2)
		words.add_child(Cards.attach(Kit.para(str(l.title), 16, Look.TEXT_DIM if l.repealed else Look.TEXT, Look.ui_bold), "law/%d" % int(l.id)))
		for x in l.changes:
			words.add_child(Cards.attach(Kit.para(Poster.capital(str(x)), 14, Look.TEXT_DIM), "law/%d" % int(l.id)))
		var how := I18n.date(int(l.date))
		if l.get("decree", false):
			how += " · " + Kit.t("shell.laws.decree")
		if l.repealed:
			how += " · " + Kit.t("shell.laws.repealed")
		var held := Kit.col(0)
		var under := Kit.flow([Cards.attach(Kit.dim(how, 13), "law/%d" % int(l.id)), Cards.skip(CompendiumPage.door({"law": int(l.id)}, 13))], 14)
		if not l.repealed and Game.mode() == "play" and Game.sees(Game.me()):
			under.add_child(Did.door(int(l.id), held))
			if Did.opened.has(Did.key(int(l.id))):
				held.add_child(Did.of(int(l.id)))
		words.add_child(under)
		var row := Kit.row([Sign.of("stamp" if l.get("decree", false) else "paper", 26, Look.TEXT_DIM if l.repealed else Look.TEXT), Kit.wide(words)], 14)
		p.add(p.pick(row, "law:%d" % int(l.id), str(l.title), [Panels.act("politics.repeal", {"law": int(l.id)}, Kit.t("ui.repeal"))] if l.reversible and Game.can_act() else []))
		p.add(held)
		p.add(Kit.line())

static func policies(p: PanelBase) -> void:
	var list: Variant = await p.get_data("politics.policies")
	if list == null:
		return
	p.add(Kit.para(Kit.t("ui.policies.about"), 15, Look.TEXT_DIM))
	var domains := {}
	for x in list:
		domains[x.domain] = str(x.domain_name)
	if p._domain == "":
		p._domain = p.args.get("domain", domains.keys()[0])
	var pick := Kit.flow([], 6)
	for d in domains:
		var b := Kit.button(Poster.capital(domains[d]), func() -> void:
			p._domain = d
			p.reload())
		b.toggle_mode = true
		b.set_pressed_no_signal(d == p._domain)
		pick.add_child(Cards.skip(b))
	p.add(pick)
	p.section(Poster.capital(domains.get(p._domain, "")))
	if list.any(func(x: Dictionary) -> bool: return x.domain == p._domain and _apart(x)):
		p.add(Poster.note(Kit.t("shell.policies.marks")))
	for x in list:
		if x.domain == p._domain:
			p.add(_lever(p, x))
	p._changed()

static func _lever(p: PanelBase, x: Dictionary) -> Control:
	var now: float = p._knobs.get(x.id, {"value": x.value}).value
	var pct: bool = x.unit in ["share", "gdp", "rate", "percent", "level"]
	var k := 100.0 if pct else 1.0
	var digits: int = p._digits(x, k)
	var say := func(v: float) -> String: return Kit.t("shell.yes" if v > 0.5 else "shell.no") if x.unit == "bool" else I18n.num(v, digits) + ("%" if pct else "")
	var name := Kit.para(Poster.capital(str(x.name)), 15)
	name.custom_minimum_size.x = 210
	name.size_flags_horizontal = Control.SIZE_FILL
	name.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	Cards.attach(name, "policy." + str(x.id))
	var shown := Kit.fixed(Kit.number(say.call(now * k), Look.TEXT, 18), 78)
	shown.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	Cards.skip(shown)
	var span := maxf(float(x.max) - float(x.min), 1e-9)
	var draw := func(v: float) -> Control: return Cards.skip(ScaleBar.of([[(v - float(x.min)) / span, Look.TEXT if p._knobs.has(x.id) else Book.ink("state")]], 1.0, [(float(x.practice) - float(x.min)) / span] if _apart(x) else [], 14.0))
	var bar := Kit.col(0)
	bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	bar.add_child(draw.call(now))
	var row := Kit.row([name, Kit.wide(bar), shown], 14)
	if not Game.can_act() or not Game.sees(Game.me()):
		return row
	var s := HSlider.new()
	s.scrollable = false
	s.min_value = x.min * k
	s.max_value = x.max * k
	s.step = 1.0 if x.unit == "bool" else maxf((x.max - x.min) * k / 400.0, 0.0001)
	s.value = now * k
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var wanted := Cards.skip(Kit.number(say.call(now * k), Look.TEXT, 22))
	s.value_changed.connect(func(v: float) -> void:
		wanted.text = say.call(v)
		shown.text = say.call(v)
		p._knobs[x.id] = {"value": v / k, "name": x.name}
		if absf(v / k - x.value) < (x.max - x.min) / 500.0:
			p._knobs.erase(x.id)
		Kit.clear(bar)
		bar.add_child(draw.call(v / k)))
	s.drag_ended.connect(func(_c: bool) -> void: p._changed())
	var knob := Kit.col(4)
	knob.add_child(Kit.row([Kit.wide(Kit.dim(Kit.t("shell.policies.now", {"n": say.call(x.value * k)}), 13)), wanted], 8))
	knob.add_child(s)
	knob.add_child(Kit.row([Kit.wide(Kit.dim(say.call(x.min * k), 13)), Kit.dim(say.call(x.max * k), 13)], 8))
	return p.pick(row, "policy." + str(x.id), str(x.name), [{"control": Cards.attach(knob, "policy." + str(x.id))}])

static func _apart(x: Dictionary) -> bool:
	return absf(float(x.practice) - float(x.value)) > (float(x.max) - float(x.min)) * 0.004
