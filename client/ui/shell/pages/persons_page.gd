class_name PersonsPage
extends RefCounted

const ROLES := ["", "politician", "mp", "senator", "governor", "minister", "journalist", "editor", "owner", "ceo", "banker", "officer", "spy", "judge", "union_leader", "cleric", "activist", "scientist", "diplomat", "criminal", "royal"]
const SORTS := ["influence", "hostile", "opinion", "age"]

static func _about(who: Dictionary) -> String:
	var out := str(who.position)
	if who.get("party_name") != null:
		out += " · " + str(who.party_name)
	elif who.get("employer_name") != null:
		out += " · " + str(who.employer_name)
	return out

static func list(p: PanelBase) -> void:
	var find := LineEdit.new()
	find.placeholder_text = Kit.t("ui.search")
	find.text = p._search
	find.text_submitted.connect(func(s: String) -> void:
		p._search = s
		p.reload())
	var role := OptionButton.new()
	for r: String in ROLES:
		role.add_item(Kit.t("ui.all_roles") if r == "" else I18n.t("role." + r))
	role.select(maxi(ROLES.find(p._role), 0))
	role.item_selected.connect(func(i: int) -> void:
		p._role = ROLES[i]
		p.reload())
	var sort := OptionButton.new()
	for s: String in SORTS:
		sort.add_item(Kit.t("sort." + s))
	sort.select(SORTS.find(p._sort))
	sort.item_selected.connect(func(i: int) -> void:
		p._sort = SORTS[i]
		p.reload())
	var q := {"sort": p._sort, "limit": 80, "search": p._search}
	if p._role != "":
		q.role = p._role
	if p.args.has("near"):
		q.near = p.args.near
	var g: Variant = await p.get_data("people.list", q)
	if g == null:
		return
	p.add(Cards.skip(Poster.lead(I18n.num(float(g.total)), Kit.t("shell.persons.lead"))))
	p.add(Kit.row([Kit.wide(find), Cards.skip(role), Cards.skip(sort)], 6))
	var head := Kit.row([Kit.fill(), Cards.skip(Kit.fixed(Kit.text(Kit.t("ui.opinion"), 13, Look.TEXT_DIM), 100)), Cards.skip(Kit.fixed(Kit.text(Kit.t("ui.influence"), 13, Look.TEXT_DIM), 100))], 14)
	p.add(head)
	for x in g.people:
		p.add(_row(x))

static func _narrow(c: Control) -> Control:
	c.custom_minimum_size.x = 100
	c.size_flags_horizontal = Control.SIZE_FILL
	return c

static func _row(x: Dictionary) -> Control:
	var c := Kit.col(-1)
	c.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	c.add_child(Kit.entity(str(x.id), str(x.name), 16))
	c.add_child(Kit.para(_about(x), 13, Look.TEXT_DIM))
	return Kit.row([Posts.face(x, 46), Kit.wide(c), _narrow(Cards.attach(Pull.of(float(x.opinion), 1.0, 1, NAN, null, 12.0), "opinion", str(x.id))), _narrow(Cards.attach(ScaleBar.of([[float(x.influence), Look.TEXT]], 1.0, [], 12.0), "influence", str(x.id)))], 14)

static func card(p: PanelBase) -> void:
	var x: Variant = await p.get_data("people.person", {"person": p.args.person})
	if x == null:
		return
	var own := str(p.args.person)
	var ink := Book.ink("state")
	var who := Kit.col(3)
	who.add_child(Kit.para(str(x.name), Look.scale("title", 32), Look.TEXT, Look.hero))
	who.add_child(Kit.para(Poster.capital(str(x.position)) + (", " + str(x.employer_name) if x.employer_name != null else ""), 17))
	var from := "%s, %s" % [Game.country_name(int(x.country)), Kit.t("ui.years", {"n": int(x.age)})]
	if x.party_name != null:
		from += " · " + str(x.party_name)
	who.add_child(Kit.para(from, 15, Look.TEXT_DIM))
	if x.goal != null:
		who.add_child(Kit.para(Kit.t("ui.goal") + ": " + str(x.goal), 15))
	who.add_child(Kit.gap(4))
	who.add_child(Cards.attach(Poster.line(Kit.t("ui.influence"), ScaleBar.of([[float(x.influence), Look.TEXT]], 1.0, [], 14.0), I18n.percent(x.influence, 0)), "influence", own))
	who.add_child(Cards.attach(Poster.line(Kit.t("ui.opinion"), Pull.of(float(x.opinion), 1.0), Kit.signed(x.opinion)), "opinion", own))
	who.add_child(Cards.skip(Poster.line(Kit.t("ui.known"), ScaleBar.of([[float(x.known), Look.TEXT_DIM]], 1.0, [], 7.0), I18n.percent(x.known, 0), "", Look.TEXT_DIM)))
	p.add(Kit.row([Poster.top(Posts.face(x, 212)), Kit.wide(who)], 24))
	if Game.can_act() and x.status != "dead":
		var moves: Array = [Cards.skip(Kit.button(Kit.t("ui.talk"), func() -> void: Game.open_panel.emit("talk", {"person": own}), true)), Cards.skip(Kit.button(Kit.t("ui.operations"), func() -> void: Game.open_panel.emit("intel", {"tab": "new_operation", "person": own})))]
		if x.get("file", false):
			moves.append(Cards.skip(Kit.button(Kit.t("files.open"), func() -> void: Game.open_panel.emit("intel", {"tab": "files", "about": own}))))
		if int(x.country) == Game.me():
			for a: String in ["reward", "punish", "arrest"]:
				moves.append(Panels.act("people." + a, {"person": own}))
		p.offer(moves)
	if not x.get("illnesses", []).is_empty():
		p.add(Kit.row([Sign.of("heart", 24, Look.fill(Look.RED)), Kit.para("%s: %s" % [Kit.t("ui.succession.health"), ", ".join(x.illnesses)], 15)], 10))
	if x.get("away") != null:
		p.add(Kit.para(Kit.t("ui.succession.away", {"date": I18n.date(int(x.away))}), 15, Look.RED))
	for f in x.get("findings", []):
		p.add(Kit.row([Sign.of("eye", 24, Look.TEXT), Kit.para(str(f.text), 15)], 10))
	p.section(Kit.t("ui.why_opinion"))
	if x.reasons.is_empty():
		p.add(Kit.dim(Kit.t("ui.nothing_known"), 15))
	p.add(_reasons(x.reasons, own))
	if x.has("reasons_us") and not x.reasons_us.is_empty():
		p.section(Kit.t("ui.why_us"))
		p.add(_reasons(x.reasons_us, own))
	if x.has("skills"):
		_skills(p, x, own, ink)
	p.section(Kit.t("ui.traits"))
	if x.traits_certainty < 0.8:
		p.add(Poster.note(Kit.t("ui.traits.uncertain", {"p": I18n.percent(x.traits_certainty, 0)})))
	p.add(Cards.skip(Poster.facts(x.traits.keys().map(func(k: String) -> Control: return Poster.line(Poster.capital(Kit.t("trait." + k)), ScaleBar.of([[float(x.traits[k]), Look.TEXT.lerp(Look.TEXT_DIM, 1.0 - float(x.traits_certainty))]], 1.0, [], 9.0))), 2)))
	if x.views != null:
		p.section(Kit.t("ui.views"))
		p.add(Compass.of(x.views))
	if not x.family.is_empty():
		p.section(Kit.t("ui.family"))
		for f in x.family:
			var n: Control = Kit.entity(str(f.person), str(f.name)) if f.person != null else Kit.text(str(f.name))
			p.add(Kit.row([Kit.wide(n), Cards.skip(Kit.text(str(f.relation) + ("" if f.alive else " †"), 14, Look.TEXT_DIM))]))
	if not x.ties.is_empty():
		p.section(Kit.t("ui.ties"))
		var met := {}
		for t in x.ties:
			var tie := "%s %s" % [t.other, t.text]
			if met.has(tie) or met.size() >= 14:
				continue
			met[tie] = true
			p.add(Kit.row([Kit.wide(Kit.entity(str(t.other), str(t.name))), Cards.skip(Kit.text(str(t.text) + (" · " + Kit.t("ui.secret") if t.secret else ""), 14, Look.TEXT_DIM)), Cards.skip(Poster.hold(Pull.of(float(t.strength), 1.0, 1, NAN, null, 10.0), 180))], 12))
		p.offer([Cards.skip(Kit.button(Kit.t("ui.ties.whole"), func() -> void: Game.open_panel.emit("people", {"tab": "network", "person": own})))])
	if not x.secrets.is_empty():
		p.section(Kit.t("ui.secrets"))
		for s in x.secrets:
			p.add(p.pick(Kit.row([Sign.of("case", 20, Look.TEXT), Kit.para(str(s.text) + (" (%s)" % Kit.t("ui.fake") if s.fake else ""), 15), Kit.gap(0) if not s.public else Cards.skip(Kit.text(Kit.t("ui.public"), 14, Look.TEXT_DIM))], 10), "secret:%d" % int(s.index), str(s.text), [Panels.act("people.blackmail", {"person": own, "secret": int(s.index)})] if not s.public and Game.can_act() else []))
	if not x.memories.is_empty():
		p.section(Kit.t("ui.memories"))
		for m in x.memories:
			p.add(Kit.row([Kit.para(str(m.text), 15), Cards.skip(Kit.text(I18n.date(int(m.date)), 13, Look.TEXT_DIM)), Cards.skip(Kit.fixed(Pull.of(float(m.weight), 1.0, 1, NAN, null, 10.0), 70))], 12))

static func _reasons(list: Array, own: String) -> Control:
	var c := Kit.col(7)
	var reach := Pull.most(list.map(func(r: Dictionary) -> float: return float(r.value)))
	for r in list:
		var words := str(r.text)
		var t := Kit.col(-1)
		t.custom_minimum_size.x = 260
		t.add_child(Kit.para(words, 15, Look.TEXT if r.known else Look.TEXT_DIM))
		if r.get("cause_text") != null:
			t.add_child(Kit.para(str(r.cause_text), 13, Look.TEXT_DIM))
		c.add_child(Kit.row([t, Kit.wide(Pull.of(float(r.value), reach)), Cards.skip(Kit.fixed(Kit.number(Kit.signed(r.value), Look.TEXT, 15), 56))], 12))
	return Cards.attach(c, "opinion", own)

static func _skills(p: PanelBase, x: Dictionary, own: String, ink: Color) -> void:
	p.section(Kit.t("ui.skills"))
	if x.skills_error > 0.015:
		p.add(Poster.note(Kit.t("ui.skills.error", {"p": I18n.num(x.skills_error * 100.0, 0)})))
	var grid := Poster.facts(x.skills.map(func(s: Dictionary) -> Control: return Cards.attach(Poster.line(Poster.capital(str(s.name)), ScaleBar.of([[float(s.value), ink]], 1.0, [], 9.0), I18n.percent(s.value, 0)), "skill." + str(s.id), own)), 1)
	p.add(grid)
	var b: Variant = x.get("basis")
	if b == null:
		return
	p.add(Kit.para(Kit.t("ui.skills.basis", {"school": b.school_name, "subject": b.subject_name}), 15, Look.TEXT_DIM))
	for y in b.posts:
		p.add(Kit.row([Kit.wide(Kit.term(str(y.name), "office." + str(y.office), 15)), Cards.skip(Kit.text(Kit.t("ui.skills.months_now" if y.now else "ui.skills.months", {"n": int(y.months)}), 14, Look.TEXT_DIM)), Cards.skip(Kit.fixed(Kit.number(I18n.percent(y.ability, 0)), 52))]))

static func conversations(p: PanelBase) -> void:
	var g: Variant = await p.get_data("people.conversations")
	if g == null:
		return
	p.add(Cards.skip(Poster.lead(str(g.size()), I18n.count("shell.talks.lead", g.size()) if not g.is_empty() else Kit.t("ui.no_talks"))))
	for t in g:
		var c := Kit.col(2)
		c.add_child(Kit.entity(str(t.person.id), str(t.person.name), 17))
		c.add_child(Kit.dim(_about(t.person), 13))
		if t.last != null:
			c.add_child(Kit.para(str(t.last.text).left(160), 15))
		p.add(p.pick(Kit.card(Kit.row([Poster.top(Posts.face(t.person, 52)), Kit.wide(c)], 14)), str(t.person.id), str(t.person.name), [{"id": "", "title": Kit.t("ui.talk"), "text": "", "run": func() -> void: Game.open_panel.emit("talk", {"person": t.person.id})}]))

static func _tone(slant: String) -> Color:
	return Look.GREEN if slant == "friendly" else Look.fill(Look.RED) if slant == "hostile" else Look.TEXT_DIM

static func media(p: PanelBase) -> void:
	var g: Variant = await p.get_data("people.media")
	if g == null or g.is_empty():
		return
	var all := maxf(g.reduce(func(n: float, m: Dictionary) -> float: return n + float(m.reach), 0.0), 1e-6)
	var share := func(s: String) -> float: return g.filter(func(m: Dictionary) -> bool: return str(m.slant) == s).reduce(func(n: float, m: Dictionary) -> float: return n + float(m.reach), 0.0) / all
	var good: float = share.call("friendly")
	var bad: float = share.call("hostile")
	p.add(Cards.skip(Poster.lead(I18n.percent(good, 0), Kit.t("shell.media.lead"))))
	p.add(Cards.skip(ScaleBar.of([[good, Look.GREEN], [maxf(1.0 - good - bad, 0.0), Look.RULE], [bad, Look.fill(Look.RED)]], 1.0, [], 24.0)))
	p.add(Cards.skip(Kit.row([Sign.of("plus", 14, Look.GREEN), Kit.text("%s %s" % [Kit.t("slant.friendly"), I18n.percent(good, 0)], 15), Kit.fill(), Kit.text("%s %s" % [Kit.t("shell.media.other"), I18n.percent(maxf(1.0 - good - bad, 0.0), 0)], 15, Look.TEXT_DIM), Kit.fill(), Sign.of("minus", 14, Look.fill(Look.RED)), Kit.text("%s %s" % [Kit.t("slant.hostile"), I18n.percent(bad, 0)], 15)], 8)))
	var order: Array = g.duplicate()
	order.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.reach) > float(b.reach))
	for m in order:
		var c := Kit.col(6)
		c.add_child(Kit.row([Kit.wide(Kit.term(str(m.name), str(m.id), 18, Look.TEXT, Look.ui_bold)), Cards.skip(Kit.row([Sign.of("plus" if m.slant == "friendly" else "minus" if m.slant == "hostile" else "circle", 12, _tone(m.slant)), Kit.text(Kit.t("slant." + m.slant), 14)], 6))], 10))
		if m.owner != null:
			c.add_child(Kit.row([Cards.skip(Kit.text(Kit.t("ui.owner") + ":", 13, Look.TEXT_DIM)), Kit.entity(str(m.owner), str(m.owner_name), 14)], 6))
		c.add_child(Cards.skip(Poster.share(Kit.t("ui.reach"), m.reach, Look.TEXT)))
		c.add_child(Cards.skip(Poster.line(Kit.t("ui.independence"), ScaleBar.of([[float(m.independence), Look.TEXT_DIM]], 1.0, [], 7.0), I18n.percent(m.independence, 0), "", Look.TEXT_DIM)))
		for q in m.inquiries:
			c.add_child(p.pick(Kit.row([Sign.of("eye", 20, Look.fill(Look.RED)), Kit.para(Kit.t("ui.inquiry", {"about": q.about_name}), 15)], 10), "story:%d" % int(q.story), "%s: %s" % [m.name, Kit.t("ui.inquiry", {"about": q.about_name})], [Panels.act("people.kill_story", {"media": m.id, "story": int(q.story)})] if Game.can_act() else []))
		if not m.journalists.is_empty():
			var crew := Kit.flow([], 16)
			for j in m.journalists.slice(0, 6):
				crew.add_child(Kit.row([Posts.face(j, 32), Kit.entity(str(j.id), str(j.name), 14)], 7))
			c.add_child(crew)
		p.add(Kit.card(Kit.row([Poster.top(Sign.of("antenna", 34, _tone(m.slant))), Kit.wide(c)], 14)))
