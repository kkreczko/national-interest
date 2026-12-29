class_name OpinionPage
extends RefCounted

static func fill(p: PanelBase) -> void:
	var s: Variant = await p.get_data("society.overview")
	if s == null:
		return
	var ink := Book.ink("society")
	p.add(Poster.lead(I18n.percent(s.mood, 0), Kit.t("shell.opinion.lead"), Trend.way("society/opinion", 0.005), 1, "mood"))
	p.add(Poster.share(Kit.t("shell.opinion.trust"), s.trust, ink, "trust"))
	p.add(Poster.share(Kit.t("shell.opinion.cohesion"), s.cohesion, ink, "cohesion"))
	p.add(Poster.share(Kit.t("shell.opinion.strikes"), s.strikes, Look.fill(Look.RED), "strikes"))
	p.section(Kit.t("ui.approval_why"), "approval")
	var why: Array = s.drivers.filter(func(x: Dictionary) -> bool: return absf(float(x.value)) >= 0.0005)
	why.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.value) > float(b.value))
	var reach := Pull.most(why.map(func(x: Dictionary) -> float: return float(x.value)))
	for x in why:
		p.add(Poster.line(Poster.capital(str(x.text)), Pull.of(float(x.value), reach), Kit.signed(float(x.value)), "approval_driver." + str(x.key).trim_prefix("why.")))
	p.add(Poster.note(Kit.t("shell.pull", {"n": I18n.percent(reach, 0)})))
	p.section(Kit.t("ui.issues"))
	for i in s.issues.slice(0, 8):
		p.add(Poster.marked(Emblems.of(Emblems.ISSUES, i.key, "speech"), Poster.share(Poster.capital(str(i.text)), i.weight, ink, "public_issue/" + str(i.key).trim_prefix("issue."))))
	if not s.unrest.is_empty():
		p.section(Kit.t("ui.unrest"), "unrest")
		for u in s.unrest:
			var here := "region:%d" % int(u.region)
			var line := Kit.row([Sign.of("banner", 24, Look.fill(Look.RED)), Kit.fixed(Kit.entity(here, u.name), Poster.LABEL), Cards.attach(Kit.wide(Poster.level(u.value, Look.fill(Look.RED))), "unrest", here)], 12)
			if not Game.action_def("society.calm").is_empty():
				line.add_child(Panels.act("society.calm", {"region": int(u.region)}))
			p.add(line)
	if Game.can_act():
		p.section(Kit.t("shell.act"))
		p.add(Poster.actions(p._actions("society.")))
	p.section(Kit.t("ui.on_map"))
	p.add(Poster.actions(["approval", "mood", "unrest", "radicalism"].map(func(l: String) -> Button: return Kit.on_map(Kit.t("layer." + l), l))))
