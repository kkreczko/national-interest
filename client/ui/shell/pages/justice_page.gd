class_name JusticePage
extends RefCounted

static func fill(p: PanelBase) -> void:
	var now := p.serial()
	var s: Variant = await p.get_data("society.prisons")
	if s == null:
		if now == p.serial():
			p.add(Cards.skip(Kit.para(Kit.t("ui.justice.none"), 15)))
		return
	var ink := Book.ink("society")
	var many := func(x: Variant) -> String: return HealthPage._many(float(x) / 1000.0)
	var full := float(s.crowding)
	p.add(Poster.lead(I18n.percent(full, 0), Kit.t("shell.justice.lead", {"n": many.call(s.inmates), "of": many.call(s.capacity)}), Trend.way("society/justice", 0.005), -1, "prison_crowding"))
	var unit := Poster.unit(maxf(float(s.capacity), float(s.inmates)) / 1000.0, 60)
	var held := roundf(float(s.inmates) / 1000.0 / unit)
	var room := roundf(float(s.capacity) / 1000.0 / unit)
	p.add(Cards.attach(Count.of([["prisoner", ink, minf(held, room)], ["prisoner", Look.fill(Look.RED), maxf(held - room, 0.0)], ["man", Look.NIGHT_RULE, maxf(room - held, 0.0)]], 32.0, 21.0), "prison_places"))
	p.add(Poster.note(Kit.t("shell.justice.unit", {"n": Poster.people(unit)})))
	for x: Array in [[int(s.riots) > 0, Kit.t("ui.justice.riots", {"n": int(s.riots), "date": I18n.date(int(s.riot)) if s.riot != null else ""}), "prison_crowding"], [s.ruling != null, Kit.t("ui.justice.ruling", {"date": I18n.date(int(s.ruling)) if s.ruling != null else "", "n": I18n.local(float(s.redress))}), "prison_crowding"], [float(s.staff.people) < 0.97 * float(s.staff.needed), Kit.t("ui.justice.staff.short", {"n": many.call(float(s.staff.needed) - float(s.staff.people))}), "inmate_make_up"]]:
		if x[0]:
			p.add(Cards.attach(Kit.row([Sign.of("minus", 18, Look.fill(Look.RED)), Kit.para(x[1], 15, Look.TEXT, Look.ui_medium)], 10), x[2]))
	p.add(Poster.facts([
		Poster.fact(I18n.num(float(s.rate), 0), Kit.t("ui.justice.rate"), "prisoners"),
		Poster.fact(Kit.t("ui.justice.months", {"n": I18n.num(float(s.stay), 1)}), Kit.t("ui.justice.term"), "prison_term"),
		Poster.fact(I18n.percent(s.reoffend, 0), Kit.t("ui.justice.reoffend"), "reoffending"),
		Poster.fact(I18n.local(float(s.cost)), Kit.t("ui.justice.cost"), "prison_bill"),
	]))
	p.section(Kit.t("ui.justice.by_cause"))
	p.add(Cards.attach(Kit.dim(Kit.t("ui.justice.by_cause.about", {"n": I18n.percent(s.remand, 0)}), 13), "inmate_make_up"))
	var most := 0.0
	for x in s.causes:
		most = maxf(most, float(x.inmates))
	var part := Poster.unit(most / 1000.0, 16)
	for x in s.causes:
		var both := Kit.col(3)
		both.add_child(Count.of([["prisoner", ink, float(x.inmates) / 1000.0 / part]], 24.0, 17.0))
		var said: Array = []
		if float(x.months) > 0.0:
			said.append(Kit.t("shell.justice.sits", {"n": I18n.num(float(x.months), 0)}))
		if float(x.returns) > 0.0:
			said.append(Kit.t("ui.justice.returns", {"n": I18n.percent(x.returns, 0)}))
		if not said.is_empty():
			both.add_child(Kit.text(", ".join(said), 13, Look.TEXT_DIM))
		p.add(Poster.line(Poster.capital(Kit.t("freed." + str(x.id))), both, many.call(x.inmates), "prison_cause/" + str(x.id)))
	p.add(Poster.note(Kit.t("shell.figure", {"n": Poster.people(part)}) + ("" if bool(s.causes_known) else " " + Kit.t("ui.justice.mix_estimate"))))
	p.section(Kit.t("shell.justice.flow"), "inmate_make_up")
	var top := maxf(maxf(float(s.entered), float(s.left)), 1.0)
	p.add(Poster.apart(Kit.t("shell.justice.entered"), ScaleBar.of([[s.entered, Look.TEXT_DIM]], top, [], 14.0), many.call(s.entered), "inmate_make_up"))
	p.add(Poster.apart(Kit.t("shell.justice.left"), ScaleBar.of([[s.left, ink]], top, [], 14.0), many.call(s.left), "inmate_make_up"))
	if absf(float(s.crime_effect)) >= 0.005:
		p.add(Cards.attach(Kit.para(Kit.t("ui.justice.effect_more" if float(s.crime_effect) < 0.0 else "ui.justice.effect_less", {"n": I18n.percent(absf(float(s.crime_effect)), 1)}), 15), "prisoners"))
	p.section(Kit.t("ui.justice.made"))
	for x in s.made:
		var line := Poster.apart(Kit.t("ui.justice.made." + str(x.id)), ScaleBar.of([[x.share, ink]], 1.0, [], 14.0), I18n.percent(x.share, 0) if bool(x.known) else Kit.t("ui.justice.about", {"n": I18n.percent(x.share, 0)}), "inmate_make_up")
		p.add(line)
	p.add(Poster.note(Kit.t("ui.justice.made.about")))
	p.add(Cards.attach(Kit.para(Kit.t("shell.justice.crew", {"staff": many.call(s.staff.people), "dead": many.call(s.deaths)}) + (" " + Kit.t("ui.justice.named", {"n": int(s.named)}) if int(s.named) > 0 else ""), 15), "inmate_make_up"))
	_courts(p, s.courts)
	_amnesty(p, s, many)

static func _courts(p: PanelBase, c: Dictionary) -> void:
	p.section(Kit.t("ui.justice.courts"))
	var wait := func(x: Variant) -> String: return Kit.t("ui.justice.months", {"n": I18n.num(float(x), 1)})
	p.add(Poster.line(Kit.t("ui.justice.backlog"), Count.of([["leaf", Look.TEXT, minf(float(c.backlog), 24.0)]], 24.0, 28.0), wait.call(c.backlog) if bool(c.known) else Kit.t("ui.justice.about", {"n": wait.call(c.backlog)}), "court_backlog"))
	p.add(Poster.line(Kit.t("ui.justice.wait"), Count.of([["leaf", Look.TEXT, minf(float(c.remand_months), 24.0)]], 24.0, 28.0), wait.call(c.remand_months), "remand_wait"))
	p.add(Poster.note(Kit.t("shell.justice.leaf")))
	var queue := float(c.backlog) / maxf(float(c.backlog_start), 0.1)
	if absf(queue - 1.0) > 0.1:
		p.add(Cards.attach(Kit.para(Kit.t("ui.justice.courts.longer" if queue > 1.0 else "ui.justice.courts.shorter", {"n": I18n.num(float(c.backlog_start), 1)}), 15), "court_backlog"))

static func _amnesty(p: PanelBase, s: Dictionary, many: Callable) -> void:
	p.section(Kit.t("ui.justice.amnesty"))
	p.add(Poster.note(Kit.t("ui.justice.amnesty.about")))
	var rows: Array = []
	var picks: Array = []
	for x in s.options:
		if float(x.share) < 0.0005:
			continue
		var name := Kit.t("freed." + str(x.who))
		if int(x.months) > 0:
			name = Kit.t("ui.justice.short", {"n": int(x.months)})
		var acts: Array = []
		if Game.can_act():
			if bool(x.by_law):
				acts = [Panels.act("society.amnesty", {"who": x.who, "months": int(x.months), "share": floorf(1000.0 * float(s.pardon_limit) / float(x.share)) / 1000.0}, Kit.t("ui.justice.pardon")), p._bill(x, name)]
			else:
				acts = [Panels.act("society.amnesty", {"who": x.who, "months": int(x.months), "share": 1.0}, Kit.t("ui.justice.release"))]
		picks.append({"key": "%s/%d" % [x.who, int(x.months)], "name": name, "items": acts})
		rows.append([Kit.text(Poster.capital(name), 15), Kit.number(many.call(x.freed), Look.TEXT, 15), Kit.number(Kit.signed(float(x.crime)) + "%", Look.score(-5.0 * float(x.crime)), 15)])
	p.add(Cards.attach(p.pick_rows(Kit.table([Kit.t("ui.justice.amnesty.head.who"), Kit.t("ui.justice.amnesty.head.freed"), Kit.t("ui.justice.amnesty.head.crime")], rows, [1.0, 0.0, 0.0]), picks), "amnesty_forecast"))
