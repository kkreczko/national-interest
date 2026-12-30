class_name HospitalsPage
extends RefCounted

static func fill(p: PanelBase) -> void:
	var s: Variant = await p.get_data("society.hospitals")
	if s == null:
		p.add(Kit.para(Kit.t("ui.hospitals.early"), 15))
		return
	var ink := Book.ink("society")
	var one := func(x: Variant) -> String: return I18n.num(float(x), 1)
	p.add(Poster.lead(Kit.t("ui.hospitals.weeks", {"n": one.call(s.wait)}), Kit.t("shell.hospitals.queue", {"n": Poster.people(float(s.queue))}), Trend.way("society/hospitals", 0.02), -1, "hospital_wait"))
	if float(s.strike) > 0.0:
		p.add(Kit.row([Sign.of("minus", 18, Look.fill(Look.RED)), Kit.para(Kit.t("ui.hospitals.strike", {"n": I18n.percent(s.strike, 0)}), 15)], 10))
	p.section(Kit.t("shell.hospitals.beds"), "hospital_beds")
	var unit := Poster.unit(float(s.beds) / 1000.0, 24)
	var all := roundf(float(s.beds) / 1000.0 / unit)
	var full := roundf(all * minf(float(s.load), 1.0))
	p.add(Cards.attach(Count.of([["bed", ink, full], ["empty_bed", Look.TEXT_DIM, all - full]], 40.0, 53.0, 11), "hospital_load"))
	p.add(Poster.note(Kit.t("shell.hospitals.beds.about", {"n": I18n.num(unit * 1000.0), "load": I18n.percent(s.load, 0), "per": one.call(s.beds_per_1000)})))
	p.section(Kit.t("ui.hospitals.staff"), "medical_staff")
	var heads := Poster.unit(float(s.staff[1].posts) / 1000.0, 40)
	for x in s.staff:
		var there := float(x.number) / 1000.0 / heads
		var gaps := maxf(float(x.posts) / 1000.0 / heads - there, 0.0)
		p.add(Poster.line(Kit.t("ui.hospitals.kind." + str(x.kind)), Count.of([["doctor" if x.kind == "doctors" else "nurse", ink, roundf(there)], ["man" if x.kind == "doctors" else "woman", Look.RULE, roundf(gaps)]], 32.0, 18.0, 20), Poster.short(float(x.number) / 1000.0), "medical_staff"))
	p.add(Poster.note(Kit.t("shell.hospitals.staff.about", {"n": I18n.num(heads * 1000.0)})))
	var rows: Array = []
	for x in s.staff:
		rows.append([Kit.term(Kit.t("ui.hospitals.kind." + str(x.kind)), "medical_staff"), _cell(I18n.percent(maxf(float(x.vacant), 0.0), 0)), _cell(I18n.num(float(x["new"]))), _cell(I18n.num(float(x.left))), _cell(I18n.num(float(x.came)))])
	p.add(Kit.table(["", Kit.t("ui.hospitals.head.vacant"), Kit.t("ui.hospitals.head.new"), Kit.t("ui.hospitals.head.left"), Kit.t("ui.hospitals.head.came")], rows, [1.3, 1.0, 1.0, 1.0, 1.0], ["", "medical_staff", "medical_staff", "medical_staff", "medical_staff"]))
	p.section(Kit.t("shell.hospitals.reach"))
	p.add(Poster.line(Kit.t("ui.hospitals.minutes"), Kit.row([Sign.of("ambulance", 30, ink), Count.of([["block", ink, roundf(float(s.minutes))]], 13.0, 16.0)], 8), Kit.t("ui.hospitals.min", {"n": I18n.num(float(s.minutes))}), "rescue_minutes"))
	p.add(Poster.line(Kit.t("ui.hospitals.medicines"), ScaleBar.of([[s.medicines, ink]], 1.0, [], 14.0), I18n.percent(s.medicines, 0), "medicine_supply"))
	p.add(Poster.line(Kit.t("ui.hospitals.private"), ScaleBar.of([[s["private"], ink]], 1.0, [], 14.0), I18n.percent(s["private"], 0), "private_care"))
	p.add(Poster.line(Kit.t("ui.hospitals.anger"), ScaleBar.of([[s.anger, Look.fill(Look.RED)]], 1.0, [], 14.0), I18n.percent(s.anger, 0), "medical_anger"))
	await _insurers(p, ink)
	p.section(Kit.t("ui.hospitals.causes"), "avoidable_deaths")
	var causes: Array = s.causes.duplicate()
	causes.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return float(x.per_100k) > float(y.per_100k))
	var grave := Poster.unit(float(causes[0].per_100k), 11)
	p.add(Poster.note(Kit.t("ui.hospitals.causes.about") + " " + Kit.t("shell.hospitals.graves", {"n": I18n.num(grave)})))
	for x in causes:
		if float(x.per_100k) / grave < 0.12:
			continue
		p.add(Poster.line(Kit.t("cause_of_death." + str(x.cause)), Count.of([["grave", Look.TEXT_DIM, float(x.per_100k) / grave]], 22.0, 25.0), one.call(x.per_100k), "death_cause." + str(x.cause)))
	p.section(Kit.t("ui.hospitals.regions"))
	var regions: Array = s.regions.duplicate()
	regions.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return float(x.load) > float(y.load))
	var lines: Array = []
	for x in regions.slice(0, 40):
		lines.append([Kit.entity("region:%d" % int(x.id), str(x.name)), _bar(float(x.load), ink), _cell(I18n.percent(x.load, 0)), _cell(one.call(x.wait)), _cell(I18n.num(float(x.minutes))), Panels.act("economy.project", {"region": int(x.id), "kind": "hospital", "size": 800}, Kit.t("ui.hospitals.build")) if Game.can_act() else Kit.text("")])
	p.add(Kit.table([Kit.t("ui.hospitals.head.region"), "", Kit.t("ui.hospitals.head.load"), Kit.t("ui.hospitals.head.wait"), Kit.t("ui.hospitals.head.minutes"), ""], lines, [1.4, 0.8, 0.8, 0.8, 0.8, 0.8], ["", "", "hospital_load", "hospital_wait", "rescue_minutes", ""]))
	if Game.can_act():
		p.section(Kit.t("ui.hospitals.act"))
		p.add(Poster.actions([Panels.act("society.health_care", {"pay": minf(float(s.tools.pay) + 0.2, 1.0)}, Kit.t("param.society.health_care.pay") + " +"), Panels.act("society.health_care", {"training": minf(float(s.tools.training) + 0.2, 1.0)}, Kit.t("param.society.health_care.training") + " +")]))

static func _insurers(p: PanelBase, ink: Color) -> void:
	var s: Variant = await p.get_data("society.insurers")
	if s == null:
		return
	p.section(Kit.t("ui.insurers"), "uninsured")
	p.add(Poster.facts([
		Poster.fact(I18n.local(float(s.price) / 1e6), Kit.t("ui.insurers.price"), "health_premium"),
		Poster.fact(I18n.percent(s.without, 1), Kit.t("ui.insurers.without"), "uninsured"),
		Cards.skip(Poster.fact(I18n.local(float(s.claims)), Kit.t("ui.insurers.claims"))),
		Cards.skip(Poster.fact(I18n.num(float(s.months), 1), Kit.t("ui.insurers.months"))),
	]))
	if float(s.unpaid) > 0.01:
		p.add(Cards.skip(Kit.para(Kit.t("ui.insurers.unpaid", {"n": I18n.percent(s.unpaid, 0)}), 15, Look.RED)))
	var rows: Array = []
	for x in s.groups:
		rows.append([Cards.skip(Kit.text(str(x.name), 15)), _bar(1.0 - float(x.without), ink), _cell(I18n.percent(x.state, 0)), _cell(I18n.percent(x.insured, 0)), _cell(I18n.percent(x.without, 0))])
	p.add(Kit.table(["", "", Kit.t("ui.insurers.head.state"), Kit.t("ui.insurers.head.insured"), Kit.t("ui.insurers.head.without")], rows, [1.4, 0.8, 0.8, 0.8, 0.8], ["", "", "uninsured", "uninsured", "uninsured"]))

static func _cell(s: String) -> Control:
	return Cards.skip(Kit.number(s, Look.TEXT, 15))

static func _bar(v: float, ink: Color) -> Control:
	var b := ScaleBar.of([[v, ink]], 1.0, [], 12.0)
	return Cards.skip(b)
