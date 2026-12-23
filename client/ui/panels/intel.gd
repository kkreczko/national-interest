extends PanelBase

const OPS := ["surveil", "gather", "recruit", "turn_officer", "bribe", "blackmail", "threaten", "intimidate", "fabricate", "disclose", "kidnap", "assassinate", "sabotage", "cyberattack", "steal_crypto", "disinformation", "fund_party", "support_coup", "plan", "trap", "interrogate"]

func title() -> String:
	return Kit.t("panel.intel")

func tabs() -> Array:
	return ["services", "operations", "new_operation", "findings"]

func fill(t: String) -> void:
	match t:
		"services": await _services()
		"operations": await _operations()
		"new_operation": _new()
		"findings": await _findings()

func _services() -> void:
	var s: Variant = await get_data("people.services")
	if s == null:
		return
	add(Kit.flow([Kit.stat(Kit.t("ui.cost.covert"), I18n.num(s.points, 0)), Kit.stat(Kit.t("ui.per_month"), "+" + I18n.num(s.points_gain, 1))], 28))
	for k in ["foreign", "counter", "cyber", "loyalty"]:
		add(Kit.meter(Kit.t("service." + k), s[k]))
	section(Kit.t("ui.agencies"))
	for a in s.agencies:
		add(Kit.row([Kit.wide(Kit.text(a.name)), Kit.wide(Kit.entity(a.head.id, a.head.name)) if a.head != null else Kit.wide(Kit.text(Kit.t("ui.vacant"), 15, Look.CHALK_DIM))]))
	section(Kit.t("ui.intel_on"))
	for x in s.intel.slice(0, 20):
		var c: int = int(x.country)
		add(Kit.row([Kit.wide(Panels.country(c)), Kit.bar(x.value), Panels.act("people.focus", {"country": c, "on": not x.focus}, Kit.t("ui.unfocus") if x.focus else Kit.t("ui.focus"))]))
	for part in ["agents", "held", "watched", "prisoners"]:
		if not s[part].is_empty():
			section(Kit.t("ui." + part))
			for p in s[part]:
				add(Panels.person_row(p, Panels.act("people.release", {"person": p.id}) if part == "prisoners" else null))
	if not s.secrets.is_empty():
		section(Kit.t("ui.secrets"))
		for x in s.secrets:
			add(Kit.row([Kit.wide(Kit.entity(x.person, x.name)), Kit.para(x.text, 14)]))

func _operations() -> void:
	var list: Variant = await get_data("people.operations")
	if list == null:
		return
	if list.is_empty():
		add(Kit.dim(Kit.t("ui.no_operations"), 15))
	for o in list:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.para(o.text + (": " + str(o.title) if o.title != null else ""), 17, Look.CHALK, Look.ui_bold), Kit.text(Kit.t("opstatus." + str(o.status).to_lower()), 14, Look.CHALK_DIM)]))
		if o.target != null:
			c.add_child(Kit.row([Kit.wide(Kit.entity(o.target, o.target_name)), Kit.bar(o.progress, Look.OCHRE)]))
		if o.words != null:
			c.add_child(Kit.para("„" + str(o.words) + "”", 15, Look.CHALK_DIM, Look.serif_italic))
		if o.note != null:
			c.add_child(Kit.dim(o.note, 14))
		c.add_child(Kit.text(Kit.t("ui.insiders"), 14, Look.CHALK_DIM))
		if o.insiders.is_empty():
			c.add_child(Kit.dim(Kit.t("ui.insiders.none")))
		for i in o.insiders:
			var extra := Kit.col(0)
			extra.size_flags_horizontal = Control.SIZE_SHRINK_END
			if i.has("suspicion"):
				extra.add_child(Kit.number(Kit.t("ui.suspicion") + " " + I18n.percent(i.suspicion, 0), Look.score(-i.suspicion), 14))
			elif i.risky:
				extra.add_child(Kit.text(Kit.t("ui.risky"), 13, Look.CINNABAR.lightened(0.2)))
			c.add_child(Panels.person_row(i, extra))
			if i.told != null and str(i.told) != "":
				c.add_child(Kit.dim(Kit.t("ui.told") + ": " + str(i.told), 13))
		if o.published != null:
			c.add_child(Kit.para(o.source.text, 15, Look.CINNABAR.lightened(0.25)))
			for p in o.source.people:
				var b := Kit.entity(p, "…")
				Panels.name_later(b, p)
				c.add_child(b)
		if str(o.status).to_lower() in ["running", "preparing"]:
			c.add_child(Kit.flow([Panels.act("people.inform", {"op": int(o.op)}), Panels.act("people.abort", {"op": int(o.op)})], 6))
		add(Kit.card(c))

func _new() -> void:
	add(Kit.dim(Kit.t("ui.new_operation.about"), 15))
	var on_person: bool = args.has("person")
	if on_person:
		var b := Kit.entity(args.person, "…", 18)
		Panels.name_later(b, args.person)
		add(b)
	for id in OPS:
		var d := Game.action_def("people." + id)
		if d.is_empty():
			continue
		var takes: bool = d.params.any(func(p: Dictionary) -> bool: return p.id == "person")
		if on_person and not takes:
			continue
		var preset := {"person": args.person} if on_person else {}
		var about := Kit.col(0)
		about.add_child(Kit.text(Game.action_text(d.id)))
		about.add_child(Kit.dim(Game.action_text(d.id, true), 13))
		add(Kit.row([about, Panels.act(d.id, preset, Kit.t("ui.prepare"))]))

func _findings() -> void:
	var list: Variant = await get_data("people.findings")
	if list == null:
		return
	if list.is_empty():
		add(Kit.dim(Kit.t("ui.no_findings"), 15))
	for f in list.slice(0, 100):
		var c := Kit.col(2)
		c.add_child(Kit.row([Kit.wide(Kit.entity(f.about, f.name)), Kit.text(I18n.date(int(f.date)), 13, Look.CHALK_DIM)]))
		c.add_child(Kit.para(f.text, 15))
		c.add_child(Kit.dim(Kit.t("ui.confidence") + " " + I18n.percent(f.confidence, 0), 13))
		add(Kit.card(c))
