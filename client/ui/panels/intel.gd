extends PanelBase

const TREND := {"up": "▲", "down": "▼", "flat": "•"}
const BAD := ["fear", "radicalism", "protest", "tension"]

const OPS := ["surveil", "gather", "vet", "recruit", "turn_officer", "bribe", "blackmail", "threaten", "intimidate", "fabricate", "disclose", "kidnap", "assassinate", "sabotage", "cyberattack", "steal_crypto", "disinformation", "fund_party", "support_coup", "plan", "trap", "interrogate"]

func title() -> String:
	return Kit.t("panel.intel")

func tabs() -> Array:
	return ["agencies", "information", "operations", "new_operation", "findings"]

func fill(t: String) -> void:
	match t:
		"agencies": await _services()
		"information": await _information()
		"operations": await _operations()
		"new_operation": _new()
		"findings": await _findings()

func _services() -> void:
	var s: Variant = await get_data("people.services")
	if s == null:
		return
	add(Kit.flow([Kit.stat(Kit.t("ui.cost.covert"), I18n.num(s.points, 0)), Kit.stat(Kit.t("ui.per_month"), "+" + I18n.num(s.points_gain * (0.5 + 0.5 * s.loyalty), 1))], 28))
	for k in ["foreign", "counter", "cyber", "loyalty"]:
		add(Kit.meter(Kit.t("service." + k), s[k]))
	section(Kit.t("ui.agencies"))
	for a in s.agencies:
		add(Kit.row([Kit.wide(Kit.text(a.name)), Kit.wide(Kit.entity(a.head.id, a.head.name)) if a.head != null else Kit.wide(Kit.text(Kit.t("ui.vacant"), 15, Look.TEXT_DIM))]))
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
		c.add_child(Kit.row([Kit.para(o.text + (": " + str(o.title) if o.title != null else ""), 17, Look.TEXT, Look.ui_bold), Kit.text(Kit.t("opstatus." + str(o.status).to_lower()), 14, Look.TEXT_DIM)]))
		if o.target != null:
			c.add_child(Kit.row([Kit.wide(Kit.entity(o.target, o.target_name)), Kit.bar(o.progress, Look.AMBER)]))
		if o.words != null:
			c.add_child(Kit.para("„" + str(o.words) + "”", 15, Look.TEXT_DIM, Look.serif_italic))
		if o.note != null:
			c.add_child(Kit.dim(o.note, 14))
		c.add_child(Kit.text(Kit.t("ui.insiders"), 14, Look.TEXT_DIM))
		if o.insiders.is_empty():
			c.add_child(Kit.dim(Kit.t("ui.insiders.none")))
		for i in o.insiders:
			var extra := Kit.col(0)
			extra.size_flags_horizontal = Control.SIZE_SHRINK_END
			if i.has("suspicion"):
				extra.add_child(Kit.number(Kit.t("ui.suspicion") + " " + I18n.percent(i.suspicion, 0), Look.score(-i.suspicion), 14))
			elif i.risky:
				extra.add_child(Kit.text(Kit.t("ui.risky"), 13, Look.RED))
			c.add_child(Panels.person_row(i, extra))
			if i.told != null and str(i.told) != "":
				c.add_child(Kit.dim(Kit.t("ui.told") + ": " + str(i.told), 13))
		if o.published != null:
			c.add_child(Kit.para(o.source.text, 15, Look.RED))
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
		c.add_child(Kit.row([Kit.wide(Kit.entity(f.about, f.name)), Kit.text(I18n.date(int(f.date)), 13, Look.TEXT_DIM)]))
		c.add_child(Kit.para(f.text, 15))
		c.add_child(Kit.dim(Kit.t("ui.confidence") + " " + I18n.percent(f.confidence, 0), 13))
		add(Kit.card(c))

func _information() -> void:
	var d: Variant = await get_data("people.narratives")
	if d == null:
		return
	var ours: Variant = await get_data("people.campaigns")
	if ours == null:
		return
	add(Kit.dim(Kit.t("ui.info.about"), 15))
	var top := [Kit.stat(Kit.t("ui.info.attention"), I18n.percent(float(d.attention.used) / float(d.attention.limit), 0)), Kit.stat(Kit.t("ui.info.trust"), I18n.percent(d.trust, 0))]
	if d.has("tools") and float(d.tools.digital_loss) > 0.004:
		top.append(Kit.stat(Kit.t("ui.info.digital_loss"), I18n.percent(d.tools.digital_loss, 1), Look.RED))
	add(Kit.flow(top, 28))
	_mood(d)
	section(Kit.t("ui.info.stories"))
	var loud: Array = d.stories.filter(func(x: Dictionary) -> bool: return x.reach >= 0.01 or x.ours)
	if loud.is_empty():
		add(Kit.dim(Kit.t("ui.info.none"), 15))
	for x in loud.slice(0, 14):
		x["country"] = d.country
		add(_story(x, false))
	if d.has("tools"):
		_tools(d.tools)
	_campaigns(ours.campaigns)
	_abroad()

func _mood(d: Dictionary) -> void:
	if d.pressure == null:
		return
	var rows := []
	for k in d.pressure:
		if absf(float(d.pressure[k])) >= 0.002:
			rows.append(k)
	if rows.is_empty() and d.toward.is_empty():
		return
	section(Kit.t("ui.info.pressure"))
	add(Kit.dim(Kit.t("ui.info.pressure.about"), 14))
	for k in rows:
		add(_effect(k, float(d.pressure[k])))
	for x in d.toward.slice(0, 5):
		add(Kit.row([Kit.wide(Panels.country(int(str(x.country).get_slice(":", 1)), 15)), Kit.signed_bar(float(x.value) * 8.0), Kit.fixed(Kit.number(Kit.signed(x.value), Look.score(signf(x.value))), 56)]))

func _effect(k: String, x: float) -> Control:
	var good := -1.0 if k in BAD else 1.0
	var b := Kit.signed_bar(x * 8.0)
	b.color = Look.GREEN if x * good > 0 else Look.RED
	return Kit.row([Kit.wide(Kit.text(Kit.t("info.feel." + k), 15)), b, Kit.fixed(Kit.number(Kit.signed(x), Look.score(signf(x * good))), 56)])

func _story(x: Dictionary, abroad: bool) -> Control:
	var c := Kit.col(6)
	var color: Color = {"up": Look.AMBER, "down": Look.TEXT_DIM, "flat": Look.TEXT}[x.trend]
	var share := Kit.number(TREND[x.trend] + " " + I18n.percent(x.reach, 0), color, 20)
	share.tooltip_text = Kit.t("ui.info.reach") + ", " + Kit.t("ui.info.trend." + x.trend)
	share.mouse_filter = Control.MOUSE_FILTER_PASS
	c.add_child(Kit.row([Kit.para(x.name, 18, Look.TEXT, Look.ui_bold), Kit.bar(x.reach, Look.AMBER, 8, 110), Kit.fixed(share, 74)]))
	c.add_child(Kit.para(x.claim, 15, Look.TEXT_DIM, Look.serif_italic))
	var notes := [Kit.text(x.origin.text, 14, Look.RED if x.origin.foreign else (Look.AMBER if x.origin.suspected else Look.TEXT_DIM)), Kit.text(Kit.t("ui.info.since") + " " + I18n.date(int(x.born)), 14, Look.TEXT_DIM)]
	if x.home != x.country:
		notes.append(Kit.text(Kit.t("ui.info.from", {"name": x.home_name}), 14, Look.TEXT_DIM))
	if x.basis != null:
		notes.append(Kit.text(x.basis_name, 14, {"facts": Look.GREEN, "mixed": Look.AMBER, "none": Look.RED}[x.basis]))
	if x.exposed != null:
		notes.append(Kit.text(Kit.t("ui.info.exposed"), 14, Look.RED))
	c.add_child(Kit.flow(notes, 18))
	var groups: Array = x.groups.duplicate()
	groups.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.share > b.share)
	var cells := []
	for g in groups.slice(0, 5):
		cells.append(Kit.text(g.name + " " + I18n.percent(g.share, 0), 14))
	c.add_child(Kit.row([_aside("ui.info.groups"), Kit.flow(cells, 16)]))
	if not x.effects.is_empty():
		var chips := []
		for k in x.effects:
			var v := float(x.effects[k])
			chips.append(Kit.text(Kit.t("info.feel." + k) + " " + Kit.signed(v), 14, Look.score(-signf(v) if k in BAD else signf(v))))
		c.add_child(Kit.row([_aside("ui.info.effects"), Kit.flow(chips, 16)]))
	var id := int(x.id)
	var acts := []
	if abroad:
		acts.append(Panels.act("people.info_amplify", {"story": id, "country": int(str(x.country).get_slice(":", 1))}))
	elif not x.reply:
		if not x.ours:
			acts.append(Panels.act("people.info_rebut", {"story": id}))
		if x.can_expose:
			acts.append(Panels.act("people.info_expose", {"story": id}))
		elif not x.origin.known:
			acts.append(Panels.act("people.info_trace", {"story": id}))
	if not acts.is_empty() and Game.can_act():
		c.add_child(Kit.flow(acts, 6))
	return Kit.card(c)

func _tools(t: Dictionary) -> void:
	section(Kit.t("ui.info.tools"))
	var shield := Kit.col(5)
	shield.add_child(Kit.text(Kit.t("ui.info.tools.shield"), 16, Look.TEXT, Look.ui_bold))
	for k in [["checkers", t.checkers], ["literacy", t.literacy], ["rules", t.platform_rules], ["transparency", t.media_transparency]]:
		shield.add_child(Kit.meter(Kit.t("ui.info." + k[0]), k[1]))
	shield.add_child(Kit.dim(Kit.t("ui.info.laws"), 13))
	shield.add_child(Kit.flow([Panels.act("people.info_checkers")], 6))
	add(Kit.card(shield))
	var voice := Kit.col(5)
	voice.add_child(Kit.text(Kit.t("ui.info.tools.voice"), 16, Look.TEXT, Look.ui_bold))
	voice.add_child(Kit.meter(Kit.t("ui.info.trolls"), t.trolls))
	if t.trolls_known != null:
		voice.add_child(Kit.para(Kit.t("ui.info.trolls_known"), 14, Look.RED))
	voice.add_child(Kit.flow([Panels.act("people.info_campaign"), Panels.act("people.info_outlet"), Panels.act("people.info_trolls"), Panels.act("people.disinformation")], 6))
	add(Kit.card(voice))
	var grip := Kit.col(5)
	grip.add_child(Kit.text(Kit.t("ui.info.tools.grip"), 16, Look.TEXT, Look.ui_bold))
	grip.add_child(Kit.meter(Kit.t("ui.info.block"), t.block, Look.RED))
	if float(t.block) > 0.0:
		grip.add_child(Kit.meter(Kit.t("ui.info.bypass"), t.bypass, Look.AMBER))
	if float(t.silenced) > 0.0:
		grip.add_child(Kit.meter(Kit.t("ui.info.silenced"), t.silenced, Look.RED))
	for x in t.shutdowns:
		grip.add_child(Kit.para(Kit.t("ui.info.shutdown", {"name": x.name, "date": I18n.date(int(x.until))}), 14))
	for x in t.revoked:
		grip.add_child(Kit.para(Kit.t("ui.info.revoked", {"name": x.name}), 14))
	var acts := [Panels.act("people.info_censor")]
	if float(t.block) + float(t.silenced) > 0.0 or not t.shutdowns.is_empty() or not t.revoked.is_empty():
		acts.append(Panels.act("people.info_censor", {"tool": "lift"}, Kit.option_text("people.info_censor", "tool", "lift")))
	grip.add_child(Kit.flow(acts, 6))
	add(Kit.card(grip))

func _campaigns(list: Array) -> void:
	section(Kit.t("ui.info.campaigns" if Game.can_act() else "ui.info.campaigns.all"))
	if list.is_empty():
		add(Kit.dim(Kit.t("ui.info.campaigns.none"), 15))
	for x in list.slice(0, 20):
		var c := Kit.col(5)
		c.add_child(Kit.row([Kit.para(x.name, 17, Look.TEXT, Look.ui_bold), Kit.bar(x.reach, Look.AMBER, 8, 110), Kit.fixed(Kit.number(TREND[x.trend] + " " + I18n.percent(x.reach, 0)), 74)]))
		var who := [Panels.country(int(str(x.target).get_slice(":", 1)), 15)]
		if not Game.can_act():
			who = [Panels.country(int(str(x.actor).get_slice(":", 1)), 15), Kit.text("→", 15, Look.TEXT_DIM)] + who
		who.append(Kit.text(x.mode_name, 14, Look.TEXT_DIM))
		who.append(Kit.text((Kit.t("ui.info.until") + " " + I18n.date(int(x.until))) if x.live else Kit.t("ui.info.over"), 14, Look.TEXT_DIM))
		c.add_child(Kit.flow(who, 14))
		if x.exposed != null:
			c.add_child(Kit.text(Kit.t("ui.info.exposed") + ": " + I18n.date(int(x.exposed)), 14, Look.RED))
		elif x.live and float(x.risk) > 0.0:
			c.add_child(Kit.meter(Kit.t("ui.info.risk"), x.risk, Look.RED))
		add(Kit.card(c))

func _abroad() -> void:
	section(Kit.t("ui.info.abroad"))
	add(Kit.dim(Kit.t("ui.info.abroad.about"), 14))
	var box := Kit.col(10)
	var pick := EntityPicker.create(["country"], -1)
	pick.picked.connect(func(e: Dictionary) -> void:
		if not e.is_empty():
			_there(box, int(str(e.id).get_slice(":", 1))))
	add(pick)
	add(box)
	if args.has("country") and int(args.country) != Game.me():
		await _there(box, int(args.country))

func _there(box: Control, c: int) -> void:
	var d: Variant = await get_data("people.narratives", {"country": c})
	if d == null or not is_instance_valid(box):
		return
	Kit.clear(box)
	box.add_child(Panels.country(c, 17))
	if d.stories.is_empty():
		box.add_child(Kit.dim(Kit.t("ui.info.abroad.none"), 15))
	for x in d.stories.slice(0, 8):
		x["country"] = d.country
		box.add_child(_story(x, true))

func _aside(key: String) -> Control:
	var c := Kit.fixed(Kit.text(Kit.t(key), 13, Look.TEXT_DIM), 92)
	c.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	return c
