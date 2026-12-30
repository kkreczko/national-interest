class_name PopulationPage
extends RefCounted

const FEW := 0.5

static func fill(p: PanelBase) -> void:
	var d: Variant = await p.get_data("society.population")
	if d == null:
		return
	var ink := Book.ink("society")
	var change := float(d.births) - float(d.deaths) + float(d.migration)
	p.add(Poster.lead(Poster.short(float(d.total)), Kit.t("shell.population.change." + ("up" if change > 0.0 else "down"), {"n": Poster.people(absf(change))}), signi(int(change)), 1, "population"))
	p.section(Kit.t("shell.population.year"))
	var most := maxf(maxf(float(d.births), float(d.deaths)), absf(float(d.migration)))
	var unit := Poster.unit(most, 16)
	for x: Array in [["births", "cradle", ink, d.births, "births"], ["deaths", "grave", Look.TEXT_DIM, d.deaths, "deaths"], ["net", "case", ink if float(d.migration) > 0.0 else Look.TEXT_DIM, d.migration, "net_migration"]]:
		p.add(Poster.line(Kit.t("shell.population." + x[0]), Count.of([[x[1], x[2], absf(float(x[3])) / unit]], 20.0, 22.0), ("+" if x[0] == "net" and float(x[3]) > 0.0 else "") + Poster.short(float(x[3])).replace("-", "−"), x[4]))
	p.add(Poster.note(Kit.t("shell.unit", {"n": Poster.people(unit)})))
	p.section(Kit.t("shell.population.ages"), "schooling")
	var crowd := Crowd.of(d)
	Cards.attach(crowd, "schooling")
	var tones := Look.colours(Looks.STEPS)
	var legend := Kit.flow([], 6)
	for e in 3:
		legend.add_child(Sign.of("man", 20, tones[e]))
		legend.add_child(Kit.text(Kit.t("shell.school.%d" % e), 13, Look.TEXT_DIM))
		legend.add_child(Kit.fixed(Control.new(), 10))
	p.add(Cards.attach(Kit.row([legend], 0), "schooling"))
	p.add(crowd)
	var told := Poster.note("")
	var tell := func() -> void: told.text = Kit.t("shell.population.figure", {"n": Poster.people(crowd.unit), "median": I18n.num(float(d.median), 1)})
	crowd.resized.connect(tell)
	tell.call_deferred()
	p.add(told)
	_graduates(p, d.graduates, ink)
	p.section(Kit.t("shell.population.burden"), "old_burden")
	var old := 10.0 * float(d.burden_old)
	p.add(Cards.attach(Count.of([["worker", ink, 10], ["pensioner", Look.TEXT_DIM, old]], 48.0, 36.0), "old_burden"))
	p.add(Poster.note(Kit.t("shell.population.burden.about", {"n": I18n.num(old * 10.0)})))
	p.add(Kit.gap(2))
	p.add(Poster.facts([
		Poster.fact(I18n.num(float(d.fertility), 2), Kit.t("ui.people.fertility"), "births_per_woman"),
		Poster.fact(Kit.t("ui.society.life_years", {"n": I18n.num(float(d.life_men), 1)}), Kit.t("ui.people.life_men"), "life_men"),
		Poster.fact(Kit.t("ui.society.life_years", {"n": I18n.num(float(d.life_women), 1)}), Kit.t("ui.people.life_women"), "life_women"),
		Poster.fact(Poster.short(float(d.army_age)), Kit.t("ui.people.army"), "army_age"),
	]))
	_births(p, d.why_births)
	if not d.forecast.is_empty():
		p.section(Kit.t("ui.people.forecast"))
		p.add(Poster.note(Kit.t("ui.people.forecast.about")))
		if Ahead.fits(d.forecast):
			p.add(Ahead.of(d.forecast, ink, float(p.args.get("ahead", 0))))
			p.add(Poster.note(Kit.t("shell.ahead.reading")))
		var list: Array = d.forecast.slice(0, 8)
		var steps := Steps.of(list.map(func(x: Dictionary) -> float: return float(x.people) / 1000.0), list.map(func(x: Dictionary) -> String: return str(int(x.year))), ink, func(v: float) -> String: return I18n.num(v, 1))
		steps.set_meta("called", Kit.t("ui.people.forecast") + ", " + Kit.t("unit.million"))
		p.add(Cards.attach(steps, "population"))
	p.section(Kit.t("ui.people.causes"), "deaths")
	var worst: float = d.causes.map(func(x: Dictionary) -> float: return float(x.dead)).max()
	for x in d.causes:
		p.add(Poster.apart(Kit.t("cause_of_death." + str(x.cause)), ScaleBar.of([[x.dead, Look.TEXT_DIM]], worst, [], 14.0), Poster.short(float(x.dead)), "death_cause." + str(x.cause)))
	_towns(p, d.towns)
	p._moves(d)
	var r: Variant = await p.get_data("society.refuge")
	if r == null:
		return
	p.section(Kit.t("ui.society.refuge"))
	for c: Control in Poster.counted([["displaced", "refugee", Look.TEXT, r.displaced, "displaced"], ["abroad", "refugee", Look.TEXT_DIM, r.abroad, "refugees_abroad"], ["guests", "refugee", ink, r.guests, "refugees_here"]].map(func(x: Array) -> Array: return [Poster.capital(Kit.t("ui.society." + x[0]))] + x.slice(1)), 16, Poster.short):
		p.add(c)
	p.add(Poster.share(Poster.capital(Kit.t("ui.society.refuge_strain")), r.strain, Look.TEXT, "refuge_strain"))
	var one := Poster.unit(maxf(maxf(float(r.displaced), float(r.abroad)), maxf(float(r.guests), 1e-9)), 16)
	for side: Array in [["shell.refuge.from", r.hosted, ink, "refugees_from/"], ["shell.refuge.to", r.ours, Look.TEXT_DIM, "refugees_to/"]]:
		var list: Array = side[1].filter(func(x: Dictionary) -> bool: return float(x.people) >= FEW).slice(0, 6)
		if list.is_empty():
			continue
		p.add(Cards.skip(Kit.text(Kit.t(side[0]), 15, Look.TEXT, Look.ui_bold)))
		for x in list:
			var id := int(str(x.country).get_slice(":", 1))
			p.add(Cards.attach(Kit.row([Kit.fixed(Panels.country(id, 15), 170), Kit.wide(Count.of([["refugee", side[2], float(x.people) / one]], 24.0)), Kit.fixed(Kit.number(Poster.short(float(x.people)), Look.TEXT, 16), Poster.VALUE)], 12), side[3] + str(id)))
	p._shelter(r, false)

static func _reasons(p: PanelBase, why: Dictionary, words: String, least: float) -> bool:
	var keys: Array = why.keys().filter(func(k: String) -> bool: return absf(float(why[k])) >= least)
	keys.sort_custom(func(a: String, b: String) -> bool: return float(why[a]) > float(why[b]))
	if keys.is_empty():
		return false
	var reach := Pull.most(keys.map(func(k: String) -> float: return float(why[k])))
	for k: String in keys:
		p.add(Cards.skip(Poster.line(Poster.capital(Kit.t(words + k)), Pull.of(float(why[k]), reach, 0), I18n.percent(float(why[k]), 1) if float(why[k]) < 0.0 else "+" + I18n.percent(float(why[k]), 1))))
	p.add(Poster.note(Kit.t("shell.pull", {"n": I18n.percent(reach, 0)})))
	return true

static func _births(p: PanelBase, why: Dictionary) -> void:
	p.section(Kit.t("ui.people.why"), "births_per_woman")
	var moved := {}
	for k: String in why:
		moved[k] = exp(float(why[k])) - 1.0
	if not _reasons(p, moved, "ui.people.why.", 0.005):
		p.add(Poster.note(Kit.t("ui.people.why.none")))

static func _towns(p: PanelBase, t: Dictionary) -> void:
	var moved := float(t.moved)
	p.section(Kit.t("ui.people.towns"), "town_share")
	p.add(Poster.facts([
		Poster.fact(I18n.percent(t.urban, 1), Kit.t("ui.people.towns.share"), "town_share"),
		Poster.fact(I18n.percent(t.slums, 1), Kit.t("ui.people.towns.slums"), "slum_share"),
	]))
	p.add(Cards.attach(Kit.para(Kit.t("ui.people.towns.moved" if moved >= 0.0 else "ui.people.towns.left", {"n": Poster.people(absf(moved))}), 15), "town_share"))
	_reasons(p, t.why, "ui.people.towns.why.", 0.0005)

static func _graduates(p: PanelBase, parts: Dictionary, ink: Color) -> void:
	p.section(Kit.t("ui.graduates"), "graduates")
	for k: String in parts:
		p.add(Poster.share(Poster.capital(Kit.t("graduates." + k)), float(parts[k]), ink, "graduates/" + k))
