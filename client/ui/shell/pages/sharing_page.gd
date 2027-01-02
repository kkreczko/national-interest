class_name SharingPage
extends RefCounted

static func fill(p: PanelBase) -> void:
	var d: Variant = await p.get_data("people.sharing")
	if d == null:
		return
	p.add(Poster.note(Kit.t("sharing.about")))
	if Game.can_act():
		p.offer([Panels.act("nations.treaty", {"kind": "intel_sharing"}, Kit.t("sharing.propose"))])
	if d.partners.is_empty():
		p.add(Poster.note(Kit.t("sharing.none")))
	for x: Dictionary in d.partners:
		p.add(_partner(p, x))
	if d.tabled.is_empty():
		return
	p.section(Kit.t("sharing.tabled"))
	for t: Dictionary in d.tabled:
		p.add(_tabled(t))

static func _partner(p: PanelBase, x: Dictionary) -> Control:
	var c := int(str(x.country).get_slice(":", 1))
	var id := "sharing.%d" % c
	var box := Kit.col(6)
	box.add_child(Kit.entity(str(x.country), str(x.name), 19))
	var notes: Array = [Kit.t("sharing.ended")]
	if x.scope != null:
		notes = [Kit.t("sharing.since", {"scope": str(x.scope_name), "since": I18n.date(int(x.since))})]
		if x.many:
			notes.append(Kit.t("sharing.group", {"name": str(x.group) if x.group != null else ""}))
		notes.append(Kit.t("sharing.ready", {"ready": int(x.ready), "held": int(x.held_back)}))
	for n: String in notes:
		box.add_child(Cards.skip(Kit.para(n, 14, Look.TEXT_DIM)))
	if x.scope != null:
		box.add_child(IntelPage._share(id + ".trust", Kit.t("sharing.trust"), Kit.t("sharing.trust.about"), float(x.trust), Look.TEXT))
		box.add_child(IntelPage._share(id + ".theirs", Kit.t("sharing.theirs"), Kit.t("sharing.theirs.about"), float(x.theirs_in_us), Look.TEXT))
		box.add_child(IntelPage._share(id + ".leaky", Kit.t("sharing.leaky"), Kit.t("sharing.leaky.about"), float(x.leaky), Look.fill(Look.RED)))
	box.add_child(Kit.row([Kit.wide(_list(Kit.t("sharing.got", {"n": int(x.got)}), x.last_got)), Kit.wide(_list(Kit.t("sharing.gave", {"n": int(x.gave)}), x.last_gave))], 24))
	var acts: Array = []
	if Game.can_act() and x.scope == null:
		acts = [Panels.act("nations.treaty", {"country": c, "kind": "intel_sharing"}, Kit.t("sharing.propose"))]
	elif Game.can_act() and not x.many:
		acts = [Panels.act("nations.treaty", {"country": c, "kind": "intel_sharing", "scope": str(x.scope)}, Kit.t("sharing.widen")), Panels.act("nations.end_treaty", {"country": c, "kind": "intel_sharing"}, Kit.t("sharing.end"))]
	return p.pick(Kit.card(box), "sharing:%d" % c, str(x.name), acts)

static func _list(head: String, rows: Array) -> Control:
	var c := Kit.col(3)
	c.add_child(Cards.skip(Kit.para(head, 15, Look.TEXT, Look.ui_bold)))
	if rows.is_empty():
		c.add_child(Cards.skip(Kit.para(Kit.t("sharing.nothing"), 14, Look.TEXT_DIM)))
	for r: Dictionary in rows:
		var line := Kit.row([Kit.wide(Kit.entity(str(r.file), str(r.name), 15)), Cards.skip(Kit.text(I18n.date(int(r.date)), 14, Look.TEXT_DIM))], 10)
		c.add_child(line)
		if r.out:
			c.add_child(Cards.skip(Kit.para(Kit.t("sharing.out"), 14, Look.RED)))
	return c

static func _tabled(t: Dictionary) -> Control:
	var c := Kit.col(2)
	c.add_child(Kit.row([Kit.wide(Kit.entity(str(t.country), str(t.country_name), 16)), Kit.wide(Kit.link(Kit.t("sharing.tabled.ours" if t.ours else "sharing.tabled.theirs", {"name": str(t.name)}), func() -> void: Game.open_panel.emit("intel", {"tab": "files", "about": str(t.file)}), 15))], 12))
	var until := I18n.date(int(t.until))
	c.add_child(Cards.skip(Kit.para(Kit.t("sharing.tabled.press", {"fear": I18n.percent(float(t.fear), 0), "pride": I18n.percent(float(t.pride), 0), "until": until}) if t.press else Kit.t("sharing.tabled.warned", {"until": until}), 14, Look.TEXT_DIM)))
	return c
