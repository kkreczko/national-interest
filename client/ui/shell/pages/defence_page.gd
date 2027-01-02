class_name DefencePage
extends RefCounted

const WAYS := ["close", "play_back", "unmask"]

static func fill(p: PanelBase) -> void:
	var d: Variant = await p.get_data("people.defence")
	if d == null:
		return
	p.add(Poster.note(Kit.t("shell.defence.about")))
	p.add(IntelPage._share("sight", Kit.t("shell.defence.sight"), Kit.t("shell.defence.sight.about"), float(d.sight), Book.ink("world")))
	_sums(p, d)
	p.section(Kit.t("shell.defence.cases"))
	if d.cases.is_empty():
		p.add(Poster.note(Kit.t("shell.defence.none")))
	for x in d.cases.slice(0, 30):
		p.add(_case(p, x))
	p.section(Kit.t("shell.defence.guarded"))
	p.add(Poster.note(Kit.t("shell.defence.guarded.about")))
	for x in d.guarded:
		var who: Control = Cards.skip(Kit.text(Kit.t("shell.defence.vote"), 16)) if x.vote else Kit.entity(x.id, x.name, 16)
		var row: Array = [Kit.wide(who), Cards.skip(Kit.text(Kit.t("shell.defence.until", {"date": I18n.date(int(x.until))}), 14, Look.TEXT_DIM))]
		p.add(p.pick(Kit.row(row, 12), "guard:%s" % x.id, Kit.t("shell.defence.vote") if x.vote else str(x.name), [Panels.act("people.unprotect", {"what": x.id}, Kit.t("shell.defence.stop"))] if Game.can_act() else []))
	if Game.can_act():
		var acts: Array = [Panels.act("people.protect")]
		if not d.guarded.any(func(x: Dictionary) -> bool: return x.vote):
			acts.append(Panels.act("people.protect", {"what": "country:%d" % Game.me()}, Kit.t("shell.defence.cover_vote")))
		p.offer(acts)

static func _sums(p: PanelBase, d: Dictionary) -> void:
	var o: Dictionary = d.own
	p.section(Kit.t("shell.defence.report", {"n": int(d.months)}))
	p.add(Poster.facts([_fact("found", d.found), _fact("unknown", d.unknown), _fact("ordered", o.ordered), _fact("known", o.known)], 4))
	var most := 1.0
	for x in d.by + d.kinds:
		most = maxf(most, float(x.count))
	for pair: Array in [["by", d.by], ["kinds", d.kinds]]:
		if pair[1].is_empty():
			continue
		p.add(Cards.skip(Kit.para(Kit.t("shell.defence." + pair[0]), 15, Look.TEXT_DIM)))
		for x in pair[1].slice(0, 6):
			var name := Poster.capital(str(x.name))
			var row := Poster.line(name, ScaleBar.of([[float(x.count) / most, Book.ink("world")]], 1.0, [], 14.0), str(int(x.count)))
			p.add(IntelPage._told(row, "met.%s.%s" % [pair[0], str(x.get("kind", x.get("country", "")))], name, Kit.t("shell.defence." + pair[0] + ".about"), float(x.count), "number"))

static func _fact(id: String, n: Variant) -> Control:
	return IntelPage._told(Poster.fact(str(int(n)), Kit.t("shell.defence.fact." + id)), "report." + id, Poster.capital(Kit.t("shell.defence.fact." + id)), Kit.t("shell.defence.fact." + id + ".about"), float(n), "number")

static func _case(p: PanelBase, x: Dictionary) -> Control:
	var c := Kit.col(6)
	var file: Array = x.get("more", [])
	var headed: bool = x.get("stands") != null or not file.is_empty()
	if headed:
		var head: Array = [Kit.wide(Kit.entity(x.target, x.target_name, 18))]
		if x.stands != null:
			head.append(IntelPage._told(Kit.text(Kit.t("shell.defence.stands." + str(x.stands)), 15, Look.GREEN if x.stands == "double" else Look.RED if x.stands == "agent" else Look.TEXT_DIM), "file.%s" % str(x.target), str(x.target_name), Kit.t("shell.defence.stands.about")))
		if not file.is_empty():
			head.append(Cards.skip(Kit.text(Kit.t("shell.defence.file", {"n": file.size() + 1}), 15, Look.TEXT_DIM)))
		c.add_child(Kit.row(head, 14))
	_entry(p, c, x, headed)
	for y: Dictionary in file:
		_entry(p, c, y, headed)
	c.add_child(Kit.line())
	return c

static func _entry(p: PanelBase, into: VBoxContainer, x: Dictionary, headed: bool) -> void:
	var c := Kit.col(6)
	var state := "turned" if x.turned else "live" if x.live else "public" if x.published != null else "unknown" if x.actor == null else "past"
	c.add_child(Kit.row([Kit.wide(Cards.skip(Kit.para(Poster.capital(str(x.text)) + (": " + str(x.place) if x.place != null else ""), 18, Look.TEXT, Look.ui_bold))), Cards.skip(Kit.text(Kit.t("shell.defence.state." + state), 15, Look.RED if state == "live" else Look.GREEN if state == "turned" else Look.TEXT_DIM))], 12))
	var who: Control = ForeignPage._who(int(x.actor)) if x.actor != null else Cards.skip(Kit.text(Kit.t("shell.defence.nobody"), 15, Look.TEXT_DIM))
	var line: Array = [who, Kit.wide(Control.new() if headed else Kit.entity(x.target, x.target_name))]
	if x.since != null:
		line.append(Cards.skip(Kit.text(I18n.date(int(x.since)), 14, Look.TEXT_DIM)))
	c.add_child(Kit.row(line, 14))
	var acts: Array = WAYS.filter(func(k: String) -> bool: return k in x.can).map(func(k: String) -> Control: return Panels.act("people." + k, {"op": int(x.op)})) if Game.can_act() else []
	into.add_child(p.pick(c, "case:%d" % int(x.op), "%s: %s" % [x.target_name, x.text], acts))

static func holds(p: PanelBase) -> void:
	var d: Variant = await p.get_data("people.defence")
	if d == null or d.holds.is_empty():
		return
	p.section(Kit.t("shell.defence.holds"))
	p.add(Poster.note(Kit.t("shell.defence.holds.about")))
	for x in d.holds:
		var id := "hold.%d" % int(x.op)
		var name := Poster.capital(str(x.place))
		var bar: Control = IntelPage._told(IntelPage._bar(float(x.depth), Book.ink("world"), 120.0), id, name, Kit.t("shell.defence.depth.%s.about" % str(x.kind)), float(x.depth))
		var cost := Kit.t("shell.defence.points", {"n": I18n.num(float(x.points), 1)}) if float(x.points) > 0.0 else Kit.t("shell.defence.money", {"sum": I18n.local(float(x.usd))})
		var c := Kit.col(4)
		c.add_child(Kit.row([Kit.wide(Kit.entity(x.target, x.target_name)), bar, Kit.fixed(Cards.skip(Kit.text(cost, 14, Look.TEXT_DIM)), 170)], 12))
		c.add_child(Cards.skip(Kit.text(name, 15, Look.TEXT_DIM)))
		var use: bool = Game.can_act() and x.kind == "implant" and str(x.sector) != "parties"
		p.add(p.pick(c, id, "%s, %s" % [x.target_name, name], [Panels.act("people.cyberattack", {"country": x.target, "sector": x.sector}, Kit.t("shell.defence.use"))] if use else []))
