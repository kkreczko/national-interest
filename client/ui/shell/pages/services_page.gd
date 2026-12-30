class_name ServicesPage
extends RefCounted

const COVERED := 0.7
const ORDER := ["workers", "farmers", "service_workers", "middle_class", "professionals", "public_servants", "entrepreneurs", "students", "retirees", "jobless"]

static func fill(p: PanelBase) -> void:
	var x: Variant = await p.get_data("politics.institutions")
	if x == null:
		return
	var b: Variant = await p.get_data("politics.bricks")
	if b == null:
		return
	var ink := Book.ink("society")
	var editor := Institutions.new()
	editor._lists = {"provider": b.providers, "funding": b.fundings, "access": b.accesses}
	editor.visible = false
	p.tree_exiting.connect(editor.free, CONNECT_ONE_SHOT)
	var list: Array = x.institutions.duplicate()
	var weak: Array = list.filter(func(i: Dictionary) -> bool: return float(i.service) < 0.9)
	p.add(Poster.lead("%d / %d" % [list.size() - weak.size(), list.size()], Kit.t("shell.services.lead"), 0, 1, ""))
	Cards.skip(p.body.get_child(-1))
	p.add(Kit.para(Kit.t("inst.about"), 15, Look.TEXT_DIM))
	p.add(Poster.note(Kit.t("shell.services.covered")))
	list.sort_custom(func(a: Dictionary, c: Dictionary) -> bool: return float(a.service) < float(c.service) - 0.02)
	for i in list:
		p.add(_one(i, editor, ink))
	if not x.rules.is_empty():
		p.section(Kit.t("inst.rules"))
		for q in x.rules:
			p.add(Kit.para(str(q.text), 15))
	if not x.black_market.is_empty():
		p.section(Kit.t("inst.black_market"))
		for q in x.black_market:
			p.add(Kit.told([Kit.wide(Kit.text(q.name, 15)), Kit.number(I18n.money(q.year, x.currency), Look.TEXT, 15)], "black_market"))
	if not x.payouts.is_empty():
		p.section(Kit.t("inst.payouts"))
		for q in x.payouts:
			p.add(Kit.para(str(q.get("name", "")), 15))

static func _one(i: Dictionary, editor: Institutions, ink: Color) -> Control:
	var topic := "institution." + str(i.id)
	var c := Kit.col(8)
	var box := Kit.col(8)
	var words := Kit.col(1)
	words.add_child(Kit.term(Poster.capital(str(i.name)), topic, 18, Look.TEXT, Look.hero))
	words.add_child(Kit.para(Kit.t("inst.now", {"provider": i.now.provider_name, "funding": i.now.funding_name, "access": i.now.access_name}), 13, Look.TEXT_DIM))
	var head := Kit.row([Matter._wide(Sign.of(Emblems.of(Emblems.BODIES, i.id), 40, ink if float(i.service) >= 0.9 else Look.fill(Look.RED))), Kit.wide(words)], 14)
	if Game.can_act():
		var b := Kit.button(Kit.t("inst.change"), func() -> void:
			if box.get_child_count() > 0:
				Kit.clear(box)
			else:
				editor._editor(i, box))
		b.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		head.add_child(Cards.skip(b))
	c.add_child(head)
	var by := {}
	for g in i.covered:
		by[str(g.group)] = float(g.value)
	var parts: Array = []
	for g: String in ORDER:
		if by.has(g):
			parts.append([Emblems.of(Emblems.GROUPS, g, "man"), ink if by[g] >= COVERED else Look.RULE, 1.0])
	if not parts.is_empty():
		words.add_child(Kit.gap(2))
		words.add_child(Cards.attach(Count.of(parts, 24.0, 20.0, parts.size()), topic))
	if i.before != null and i.until != null:
		c.add_child(Kit.para(Kit.t("inst.moving", {"date": I18n.date(int(i.until))}), 15, Look.TEXT, Look.ui_medium))
	if absf(float(i.service) - 1.0) > 0.02:
		c.add_child(Poster.line(Poster.capital(Kit.t("inst.service")), Poster.level(clampf(i.service, 0, 1), ink if float(i.service) >= 0.9 else Look.fill(Look.RED)), I18n.percent(i.service, 0), topic))
	if float(i.disorder) > 0.02:
		c.add_child(Poster.share(Poster.capital(Kit.t("inst.disorder")), i.disorder, Look.fill(Look.RED), "institution_disorder/" + str(i.id)))
	c.add_child(box)
	return Kit.card(c)
