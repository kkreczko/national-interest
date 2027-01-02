class_name SwayPage
extends RefCounted

static func _t(key: String, args := {}) -> String:
	return Kit.t("ui.sway." + key, args)

static func _told(words: String, topic: String, size := 15, color := Look.TEXT, font: Font = null) -> Control:
	return Cards.attach(Kit.para(words, size, color, font), topic)

static func points(v: float) -> String:
	return ("+" if v > 0.0 else "") + I18n.num(v * 100.0, 2)

static func fill(p: PanelBase) -> void:
	var ask := {}
	if p.args.has("sway_party"):
		ask["party"] = p.args.sway_party
	if p.args.has("sway_sum"):
		ask["amount"] = p.args.sway_sum
	var g: Variant = await p.get_data("cabinet.sway", ask)
	if g == null:
		return
	if g.vote == null:
		p.add(Kit.para(_t("none"), 16))
		return
	var left := maxi(int(g.vote.months), 0)
	p.add(Poster.lead(str(left), I18n.count("ui.sway.lead", left, {"what": g.vote.name, "date": I18n.date(int(g.vote.date))}), 0, 0, "next_election"))
	p.add(Poster.note(_t("about")))
	_money(p, g)
	_law(p, g)
	if g.has("gift"):
		_gift(p, g)
	if g.has("rules"):
		_date(p, g)
		_rules(p, g)
		_ahead(p, g)
		_press(p, g)
		_force(p)
	if g.has("past") and not g.past.is_empty():
		_past(p, g)

static func _money(p: PanelBase, g: Dictionary) -> void:
	p.section(_t("money"))
	p.add(_told(_t("money.about", {"sum": I18n.local(g.pot)}), "campaign_pot"))
	var most: float = g.parties.reduce(func(n: float, x: Dictionary) -> float: return maxf(n, float(x.own) + float(x.given)), 1e-9)
	var list: Array = g.parties.duplicate()
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.own) > float(b.own))
	for x in list:
		if float(x.polls) < 0.004:
			continue
		var c := Kit.col(2)
		var bars: Array = [[float(x.own), AssemblyPage.tone(x.party)]]
		if float(x.given) > 0.0:
			bars.append([float(x.given), Look.TEXT])
		c.add_child(Kit.row([AssemblyPage.block(x.party), Kit.fixed(Kit.term(str(x.party.short), str(x.party.ref), 16, Look.TEXT, Look.ui_bold), 62), Kit.wide(ScaleBar.of(bars, most, [], 14.0)), Kit.number(I18n.local(float(x.own) + float(x.given)), Look.TEXT, 16, "campaign_money/%d" % int(x.party.id))], 10))
		c.add_child(_told(_t("double", {"votes": points(x.double.votes[0]), "low": points(x.double.votes[1]), "high": points(x.double.votes[2])}), "gift_effect/%d:%s" % [int(x.party.id), str(float(x.own))], 13, Look.TEXT_DIM))
		p.add(c)

static func _law(p: PanelBase, g: Dictionary) -> void:
	p.section(_t("law"))
	var l: Dictionary = g.law
	var say: Array = [_t("law.limit", {"sum": I18n.local(l.limit)}) if l.limit != null else _t("law.unlimited")]
	if l.anonymous == null:
		say.append(_t("law.nameless"))
	else:
		say.append(_t("law.named", {"sum": I18n.local(l.anonymous)}) if float(l.anonymous) > 0.0 else _t("law.named.all"))
	say.append(_t("law.firms.no" if l.firms else "law.firms.yes"))
	say.append(_t("law.foreign.no" if l.foreign else "law.foreign.yes"))
	for s: String in say:
		p.add(_told(s, "gift_limit"))

static func _gift(p: PanelBase, g: Dictionary) -> void:
	var x: Dictionary = g.gift
	p.section(_t("gift"), "action.people.fund_campaign")
	p.add(_told(_t("gift.about", {"sum": I18n.local(x.free)}), "purse_free"))
	var who := OptionButton.new()
	for i in g.parties.size():
		who.add_item(str(g.parties[i].party.name))
		if int(g.parties[i].party.id) == int(x.party.id):
			who.select(i)
	who.item_selected.connect(func(i: int) -> void:
		p.args["sway_party"] = g.parties[i].party.ref
		p.reload())
	var sums: Array = _sums(g, x)
	var how := OptionButton.new()
	for i in sums.size():
		how.add_item(I18n.local(sums[i]))
		if is_equal_approx(sums[i], float(x.sum)):
			how.select(i)
	how.item_selected.connect(func(i: int) -> void:
		p.args["sway_sum"] = sums[i]
		p.reload())
	p.add(Kit.row([Kit.wide(who, 2.0), Kit.wide(how)], 12))
	var e: Dictionary = x.effect
	var gain := "gift_effect/%d:%s" % [int(x.party.id), str(float(x.sum))]
	p.add(_told(_t("effect", {"votes": points(e.votes[0]), "low": points(e.votes[1]), "high": points(e.votes[2])}), gain, 17, Look.TEXT, Look.ui_bold))
	if g.vote.kind == "Parliament":
		p.add(_told(_t("effect.none") if int(e.seats[0]) == 0 and int(e.seats[2]) == 0 else _t("effect.seats", {"n": int(e.seats[0]), "low": int(e.seats[1]), "high": int(e.seats[2])}), gain))
	p.add(_told(_t("effect.room", {"sum": I18n.local(x.room)}), "gift_room/%d" % int(x.party.id)))
	p.add(Poster.note(_t("effect.about")))
	for w in x.ways:
		p.add(_way(p, g, x, w))

static func _sums(g: Dictionary, x: Dictionary) -> Array:
	var out: Array = [float(x.sum)]
	if g.law.limit != null:
		out.append(float(g.law.limit))
	for part: float in [0.01, 0.05, 0.2, 1.0]:
		out.append(float(g.pot) * part)
	out.append(float(x.room))
	out.append(float(x.free))
	var free := float(x.free)
	out = out.filter(func(v: float) -> bool: return v > 0.0 and (v <= free * 1.000001 or is_equal_approx(v, float(x.sum))))
	out.sort()
	var clean: Array = []
	for v: float in out:
		if clean.is_empty() or v > clean[-1] * 1.02 or is_equal_approx(v, float(x.sum)):
			clean.append(v)
	return clean

static func _way(p: PanelBase, g: Dictionary, x: Dictionary, w: Dictionary) -> Control:
	var c := Kit.col(4)
	var id := str(w.id)
	var item := "%s:%d:%s" % [id, int(x.party.id), str(float(x.sum))]
	var foul: bool = not w.broken.is_empty()
	c.add_child(Kit.row([Kit.wide(Kit.para(Kit.t("choice.fund_campaign.way." + id), 17, Look.TEXT, Look.ui_bold)), Cards.attach(Kit.text(_t("illegal") if foul else _t("legal"), 14, Look.RED if foul else Look.GREEN, Look.ui_bold), "gift_limit")], 12))
	for b in w.broken:
		c.add_child(_told(_t("broken." + str(b)), "gift_limit", 14, Look.RED))
	if w.via != null:
		c.add_child(_told(_t("via", {"name": w.via.name}), str(w.via.id), 14))
	if w.firm != null:
		c.add_child(_told(_t("firm", {"name": w.firm.name}), str(w.firm.id), 14))
	c.add_child(_told(_t("open.known") if id == "open" else I18n.count("ui.sway.know", int(w.know), {"n": int(w.know)}), "gift_circle/" + item, 14, Look.TEXT_DIM))
	if float(w.gap) > 0.0:
		c.add_child(_told(_t("gap.found" if w.found else "gap.passes", {"gap": I18n.percent(w.gap), "seen": I18n.percent(w.seen), "n": int(x.audit_months)}), "gift_gap/" + item, 14, Look.RED if w.found else Look.TEXT_DIM))
	elif id != "open":
		c.add_child(_told(_t("gap.none"), "gift_gap/" + item, 14, Look.TEXT_DIM))
	var acts: Array = []
	if w.stop != null:
		c.add_child(_told(I18n.error(str(w.stop)), "action.people.fund_campaign", 14, Look.RED))
	else:
		var preset := {"party": x.party.ref, "amount": x.sum, "way": id}
		if w.via != null:
			preset["via"] = w.via.id
		if w.firm != null:
			preset["firm"] = w.firm.id
		acts = [Panels.act("people.fund_campaign", preset, _t("give"))]
	return p.pick(Kit.card(c), "way:" + id, Kit.t("choice.fund_campaign.way." + id), acts if Game.can_act() else [])

static func _date(p: PanelBase, g: Dictionary) -> void:
	p.section(_t("date"))
	if g.date.stop != null:
		p.add(_told(_t("date.closed", {"why": I18n.error(str(g.date.stop))}), "next_election"))
		return
	p.add(Kit.para(_t("date.open"), 15))
	p.offer([Panels.act("politics.early_election")], _t("date"))

static func _rules(p: PanelBase, g: Dictionary) -> void:
	var r: Dictionary = g.rules
	p.section(_t("rules"))
	p.add(_told(_t("rules.now", {"threshold": I18n.percent(r.threshold), "districts": I18n.percent(r.districts)}), "voting_rules"))
	p.add(Kit.para(_t("rules.about"), 15))
	if r.court:
		p.add(_told(_t("rules.court") + (" " + _t("rules.late", {"n": int(r.settled)}) if r.late else ""), "voting_court", 15, Look.RED if r.late else Look.TEXT))
	for o in r.options:
		var c := Kit.col(3)
		var n := int(o.mine)
		var topic := "voting_change/%s:%s" % [str(float(o.districts)), str(float(o.threshold))]
		c.add_child(_told(_t("rules.option", {"threshold": I18n.percent(o.threshold), "districts": I18n.percent(o.districts), "n": ("+" if n > 0 else "") + str(n)}), topic, 15, Look.TEXT, Look.ui_medium))
		if o.parties.is_empty():
			c.add_child(Kit.para(_t("rules.same"), 14, Look.TEXT_DIM))
		else:
			var line: Array = []
			for x in o.parties:
				line.append("%s %s%d" % [str(x.party.short), "+" if int(x.change) > 0 else "", int(x.change)])
			c.add_child(_told(", ".join(line), topic, 14, Look.TEXT_DIM))
		p.add(c)
	p.add(Kit.row([Kit.term(str(g.policies.election_threshold), "policy.election_threshold", 15), Kit.term(str(g.policies.district_seats), "policy.district_seats", 15)], 18))
	p.add(Poster.note(_t("rules.map")))

static func _ahead(p: PanelBase, g: Dictionary) -> void:
	var a: Dictionary = g.ahead
	p.section(_t("ahead"), "action.economy.pay_ahead")
	p.add(Kit.para(_t("ahead.about"), 15))
	if a.running != null:
		var r: Dictionary = a.running
		var kind := Kit.t("choice.pay_ahead.kind." + str(r.kind))
		if int(r.left) > 0:
			p.add(_told(_t("ahead.on", {"kind": kind, "part": I18n.percent(r.part), "n": int(r.left), "sum": I18n.local(float(r.owed) + float(r.monthly) * int(r.left))}), "ahead_owed", 15, Look.TEXT, Look.ui_bold))
		else:
			p.add(_told(_t("ahead.back", {"kind": kind, "sum": I18n.local(r.owed)}), "ahead_owed", 15, Look.TEXT, Look.ui_bold))
		return
	for k in a.kinds:
		p.add(p.pick(_told(_t("ahead.kind", {"kind": Kit.t("choice.pay_ahead.kind." + str(k.kind)), "sum": I18n.local(k.monthly), "group": k.name, "part": I18n.percent(k.of_income)}), "paid_ahead." + str(k.kind)), "ahead:%s" % k.kind, Kit.t("choice.pay_ahead.kind." + str(k.kind)), [Panels.act("economy.pay_ahead", {"kind": k.kind, "part": 0.2, "months": clampi(int(g.vote.months), 1, 12)})] if Game.can_act() else []))

static func _press(p: PanelBase, g: Dictionary) -> void:
	p.section(_t("press"))
	p.add(_told(_t("press.about", {"owned": int(g.press.owned), "all": int(g.press.all)}), "state_newsrooms"))
	p.add(Kit.term(str(g.policies.state_media), "policy.state_media", 15))
	p.add(Kit.para(_t("press.risk"), 15))
	p.offer([Panels.act("people.surveil"), Panels.act("people.gather"), Panels.act("people.fabricate")], _t("press"))

static func _force(p: PanelBase) -> void:
	p.section(_t("force"))
	p.add(Kit.para(_t("force.about"), 15))
	p.add(Kit.para(_t("force.ban"), 15))
	p.offer([Panels.act("politics.register"), Panels.act("politics.rig")], _t("force"))

static func _past(p: PanelBase, g: Dictionary) -> void:
	p.section(_t("past"))
	for v in g.past:
		for x in v.list:
			p.add(Kit.row([AssemblyPage.block(x.party), Kit.wide(_told(_t("past.line", {"date": I18n.date(int(v.date)), "party": x.party.name, "sum": I18n.local(x.given), "votes": points(x.effect.votes[0]), "low": points(x.effect.votes[1]), "high": points(x.effect.votes[2]), "n": int(x.effect.seats[0])}), "past_gift/%d:%d" % [int(v.date), int(x.party.id)]))], 10))
