class_name MajorityPage
extends RefCounted

static func fill(p: PanelBase) -> void:
	var now := p.serial()
	var g: Variant = await p.get_data("politics.tenure")
	if g == null:
		if now == p.serial():
			p.add(Kit.dim(Kit.t("ui.majority.none"), 15))
		return
	p.add(Poster.lead("%d / %d" % [int(g.seats), int(g.seats_total)], Kit.t("shell.majority.lead", {"n": int(g.majority)}), Trend.way("cabinet/majority"), 1, "coalition"))
	if g.forming != null:
		p.add(to_talks())
	if g.bench != null:
		_bench(p, g)
	if g.budget.rolled:
		p.add(_alarm(Kit.t("ui.majority.rolled", {"date": I18n.date(int(g.budget.next))}), "rolled_budget"))
	if g.motion != null:
		p.add(_alarm(Kit.t("ui.majority.motion", {"what": g.motion.name, "date": I18n.date(int(g.motion.due))}), "censure"))
	if g.count != null:
		_chamber(p, g)
	if not g.partners.is_empty():
		p.section(Kit.t("ui.majority.partners"), "partner_case")
		for x in g.partners:
			p.add(_partner(x))
	if g.count != null:
		_votes(p, g)
	p.section(Kit.t("ui.majority.rules"), "tenure")
	p.add(Cards.attach(Kit.para(Reins.first(str(g.type_name)), 15, Look.TEXT, Look.ui_bold), "tenure"))
	for r in g.rules:
		p.add(Kit.para(str(r), 15))
	if Game.sees(Game.me()) and g.bench == null:
		p.add(Poster.actions([Panels.act("politics.coalition"), Panels.act("politics.confidence_vote"), Panels.act("politics.early_election")] + ([Panels.act("politics.opposition", {"on": true}, Kit.t("ui.majority.go"))] if g.mine != null else [])))
	if not g.past.is_empty():
		p.section(Kit.t("ui.majority.past"), "censure")
		for x in g.past:
			p.add(Cards.attach(Kit.row([Kit.wide(Kit.para(str(x.name), 15)), Kit.text("%d : %d" % [int(x.support), int(x.against)], 15, Look.RED if x.fell else Look.TEXT, Look.ui_bold), Kit.dim(I18n.date(int(x.date)), 13)], 10), "censure"))

static func to_talks() -> Control:
	return Kit.row([Sign.of("ballot", 30, Look.fill(Look.RED)), Kit.wide(Kit.para(Kit.t("ui.talks.going"), 15, Look.TEXT, Look.ui_bold)), Cards.skip(Kit.button(Kit.t("ui.inbox.room.talks"), func() -> void: Game.open_panel.emit("cabinet", {"tab": "talks"})))], 12)

static func _alarm(words: String, topic: String) -> Control:
	return Cards.attach(Kit.row([Sign.of("ballot", 30, Look.fill(Look.RED)), Kit.para(words, 15, Look.TEXT, Look.ui_bold)], 12), topic)

static func _chamber(p: PanelBase, g: Dictionary) -> void:
	var ours := []
	var theirs := []
	for v in g.count.voters:
		(ours if v.get("governing", false) else theirs).append(v)
	var by_view := func(a: Dictionary, b: Dictionary) -> bool: return int(a.seats) > int(b.seats)
	ours.sort_custom(by_view)
	theirs.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return int(a.seats) < int(b.seats))
	var list: Array = (ours + theirs).map(func(v: Dictionary) -> Dictionary: return {"seats": v.seats, "color": v.party.color})
	var c := Chamber.of(list, int(g.seats_total), int(g.majority))
	Cards.attach(c, "majority")
	var hub := Kit.col(-6)
	var big := Kit.text(("+" if g.seats >= g.majority else "−") + str(absi(int(g.seats) - int(g.majority))), 48, Look.TEXT, Look.hero)
	big.add_theme_font_size_override("font_size", Look.scale("lead", 48))
	for l: Label in [big, Kit.text(Kit.t("shell.majority.hub." + ("over" if g.seats >= g.majority else "short")), 13, Look.TEXT_DIM)]:
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		hub.add_child(l)
	hub.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	hub.grow_vertical = Control.GROW_DIRECTION_BEGIN
	hub.mouse_filter = Control.MOUSE_FILTER_IGNORE
	c.add_child(hub)
	p.add(c)
	var two := Kit.row([], 24)
	for side: Array in [["shell.majority.ours", ours], ["shell.majority.theirs", theirs]]:
		var f := Kit.col(4)
		f.add_child(Kit.text(Kit.t(side[0], {"n": side[1].reduce(func(n: int, v: Dictionary) -> int: return n + int(v.seats), 0)}), 15, Look.TEXT, Look.ui_medium))
		var names := Kit.flow([], 12)
		if side[0] == "shell.majority.theirs":
			side[1].reverse()
		for v in side[1]:
			names.add_child(_party(v.party, str(int(v.seats))))
		f.add_child(names)
		Cards.attach(f.get_child(0), "coalition" if side[0] == "shell.majority.ours" else "majority")
		two.add_child(f)
	p.add(two)

static func _party(x: Dictionary, after := "") -> Control:
	var tone := Look.lift(Color(str(x.color)), Look.SHEET)
	var d := Medallion._new(13.0)
	d._ground = tone
	var l := Kit.text(str(x.short) if str(x.get("short", "")) != "" else str(x.name), 15)
	l.tooltip_text = str(x.name)
	l.mouse_filter = Control.MOUSE_FILTER_PASS
	Cards.attach(l, str(x.ref))
	var r := Kit.row([d, l], 6)
	if after != "":
		r.add_child(Cards.attach(Kit.text(after, 15, Look.TEXT, Look.ui_bold), "censure/" + str(int(x.id))))
	r.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	return r

static func _partner(x: Dictionary) -> Control:
	var topic := "partner_case/" + str(int(x.party.id))
	var leaves: bool = x.value > 0
	var tone := Look.lift(Color(str(x.party.color)), Look.SHEET)
	var c := Kit.col(8)
	var d := Medallion._new(18.0)
	d._ground = tone
	c.add_child(Kit.row([d, Kit.wide(Kit.text(str(x.party.name), 18, Look.TEXT, Look.ui_bold)), Kit.text(Kit.t("shell.majority.seats", {"n": int(x.seats)}), 15, Look.TEXT_DIM), Sign.of("minus" if leaves else "plus", 14, Look.fill(Look.RED) if leaves else Look.GREEN), Kit.text(Kit.t("ui.majority.leaves") if leaves else Kit.t("ui.majority.stays"), 15, Look.TEXT, Look.ui_bold)], 9))
	var pull := 0.5 + 0.5 * float(x.value)
	var bar := ScaleBar.of([[pull, tone]], 1.0, [0.5], 14.0)
	c.add_child(Kit.row([Kit.text(Kit.t("shell.majority.stay"), 13, Look.TEXT_DIM), bar, Kit.text(Kit.t("shell.majority.leave"), 13, Look.TEXT_DIM)], 10))
	var why: Array = x.why.duplicate()
	why.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return absf(float(a.value)) > absf(float(b.value)))
	var two := GridContainer.new()
	two.columns = 2
	two.add_theme_constant_override("h_separation", 18)
	two.add_theme_constant_override("v_separation", 4)
	two.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for y in why.slice(0, 6):
		var r := Poster.reason(str(y.text), -float(y.value))
		if r:
			two.add_child(r)
	c.add_child(two)
	if int(x.kept) + int(x.broken) > 0:
		c.add_child(Cards.attach(Kit.dim(Kit.t("ui.majority.word", {"kept": int(x.kept), "broken": int(x.broken)}), 13), "pledge"))
	return Cards.attach(Kit.card(c), topic)

static func _votes(p: PanelBase, g: Dictionary) -> void:
	var n: Dictionary = g.count
	p.section(Kit.t("ui.majority.count"), "censure")
	var bar := ScaleBar.of([[n.support, Look.TEXT], [n.away, Look.RULE], [n.against, Look.fill(Look.RED)]], float(g.seats_total), [float(g.seats_total) - float(n.needed)], 24.0, Callable(), 2)
	p.add(Cards.attach(bar, "censure"))
	p.add(Cards.attach(Kit.row([
		Sign.of("plus", 14, Look.GREEN), Kit.text(Kit.t("shell.majority.for", {"n": int(n.support)}), 15, Look.TEXT, Look.ui_medium), Kit.fill(),
		Kit.text(Kit.t("shell.majority.away", {"n": int(n.away)}), 15, Look.TEXT_DIM), Kit.fill(),
		Sign.of("minus", 14, Look.fill(Look.RED)), Kit.text(Kit.t("shell.majority.against", {"n": int(n.against), "of": int(n.needed)}), 15, Look.TEXT, Look.ui_medium)], 10), "censure"))
	if g.rival != null:
		p.add(Kit.row([Kit.term(Kit.t("ui.majority.rival"), "censure", 15, Look.TEXT_DIM), Kit.flow(g.rival.map(func(x: Dictionary) -> Control: return _party(x)), 12)], 12))
	for v in n.voters:
		var asked: bool = Game.can_act() and g.bench != null and int(v.party.id) != int(g.bench.id)
		var backing: bool = v.get("backing") != null
		if not backing and (v.get("governing", false) and v.side > 0 or not v.get("governing", false) and v.side < 0 and not asked):
			continue
		var topic := "censure/" + str(int(v.party.id))
		var word := Kit.t("ui.majority.side_" + ("against" if v.side < 0 else ("for" if v.side > 0 else "away")))
		var line := Kit.row([Kit.fixed(_party(v.party, str(int(v.seats))), Poster.LABEL), Kit.fixed(Kit.text(word, 15), 130), Kit.fill()], 12)
		Cards.attach(line, topic)
		if asked:
			line.add_child(Panels.act("politics.accord", {"party": str(v.party.ref)}, Kit.t("ui.majority.accord")))
		p.add(line)
		if backing:
			p.add(Cards.attach(Kit.dim(Kit.t("ui.majority.backing_ends" if v.backing.notice != null else "ui.majority.backing", {"open": int(v.backing.open), "kept": int(v.backing.kept), "broken": int(v.backing.broken)}), 14), "pledge"))

static func _bench(p: PanelBase, g: Dictionary) -> void:
	p.add(Kit.row([Kit.wide(Kit.para(Kit.t("ui.majority.bench"), 17, Look.TEXT, Look.ui_bold)), Panels.party_tag(g.bench)]))
	p.add(Kit.meter(Kit.t("ui.majority.voice"), float(g.voice) / 100.0, Look.BLUE, "", "opposition_voice"))
	p.add(Kit.flow([Panels.act("politics.motion"), Panels.act("politics.rally"), Panels.act("politics.opposition", {"on": false}, Kit.t("ui.majority.back"))], 6))
