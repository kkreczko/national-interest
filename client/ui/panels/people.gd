extends PanelBase

var _role := ""
var _search := ""
var _sort := "influence"
var _all := false

func title() -> String:
	return Kit.t("panel.people")

func tabs() -> Array:
	return ["list", "card", "network"] if args.has("person") else ["list", "conversations", "media"]

func fill(t: String) -> void:
	match t:
		"list": await _list()
		"card": await _card()
		"network": await _network()
		"conversations": await _conversations()
		"media": await _media()

func _list() -> void:
	var find := LineEdit.new()
	find.placeholder_text = Kit.t("ui.search")
	find.text = _search
	find.text_submitted.connect(func(s: String) -> void:
		_search = s
		reload())
	var role := OptionButton.new()
	var roles := ["", "politician", "mp", "senator", "governor", "minister", "journalist", "editor", "owner", "ceo", "banker", "officer", "spy", "judge", "union_leader", "cleric", "activist", "scientist", "diplomat", "criminal", "royal"]
	for r in roles:
		role.add_item(Kit.t("ui.all_roles") if r == "" else I18n.t("role." + r))
	role.select(maxi(roles.find(_role), 0))
	role.item_selected.connect(func(i: int) -> void:
		_role = roles[i]
		reload())
	var sort := OptionButton.new()
	for s in ["influence", "hostile", "opinion", "age"]:
		sort.add_item(Kit.t("sort." + s))
	sort.select(["influence", "hostile", "opinion", "age"].find(_sort))
	sort.item_selected.connect(func(i: int) -> void:
		_sort = ["influence", "hostile", "opinion", "age"][i]
		reload())
	add(Kit.row([Kit.wide(find), role, sort], 6))
	var q := {"sort": _sort, "limit": 80, "search": _search}
	if _role != "":
		q.role = _role
	if args.has("near"):
		q.near = args.near
	var r: Variant = await get_data("people.list", q)
	if r == null:
		return
	add(Kit.dim(Kit.t("ui.people.count", {"n": int(r.total)})))
	for p in r.people:
		add(Panels.person_row(p, Kit.bar(p.influence, Look.AMBER, 8, 44)))

func _card() -> void:
	var p: Variant = await get_data("people.person", {"person": args.person})
	if p == null:
		return
	var who := Kit.col(2)
	who.add_child(Kit.text(p.name, 26, Look.TEXT, Look.serif_bold))
	who.add_child(Kit.para(p.position + (" · " + str(p.employer_name) if p.employer_name != null else ""), 15, Look.TEXT_DIM))
	who.add_child(Kit.dim("%s, %s" % [Game.country_name(int(p.country)), Kit.t("ui.years", {"n": int(p.age)})]))
	if p.party_name != null:
		who.add_child(Kit.dim(p.party_name))
	if p.goal != null:
		who.add_child(Kit.para(Kit.t("ui.goal") + ": " + p.goal, 15))
	add(Kit.row([Portrait.of(p, 112), who], 16))
	add(Kit.flow([
		Kit.stat(Kit.t("ui.influence"), I18n.percent(p.influence, 0)),
		Kit.stat(Kit.t("ui.opinion"), Kit.signed(p.opinion), Kit.opinion_color(p.opinion)),
		Kit.stat(Kit.t("ui.known"), I18n.percent(p.known, 0), Look.TEXT, Kit.t("ui.known.about")),
	], 26))
	if Game.can_act() and p.status != "dead":
		add(Kit.flow([Kit.button(Kit.t("ui.talk"), func() -> void: Game.open_panel.emit("talk", {"person": args.person}), true), Kit.button(Kit.t("ui.operations"), func() -> void: Game.open_panel.emit("intel", {"tab": "new_operation", "person": args.person}))], 6))
		if int(p.country) == Game.me():
			add(Kit.flow([Panels.act("people.arrest", {"person": args.person}), Panels.act("people.reward", {"person": args.person}), Panels.act("people.punish", {"person": args.person})], 6))
	if not p.get("illnesses", []).is_empty():
		add(Kit.para("%s: %s" % [Kit.t("ui.succession.health"), ", ".join(p.illnesses)], 15, Look.AMBER))
	if p.get("away") != null:
		add(Kit.para(Kit.t("ui.succession.away", {"date": I18n.date(int(p.away))}), 15, Look.RED))
	section(Kit.t("ui.why_opinion"))
	if p.reasons.is_empty():
		add(Kit.dim(Kit.t("ui.nothing_known")))
	add(_reasons(p.reasons))
	if p.has("reasons_us") and not p.reasons_us.is_empty():
		section(Kit.t("ui.why_us"))
		add(_reasons(p.reasons_us))
	if p.has("skills"):
		_skills(p)
	section(Kit.t("ui.traits"))
	if p.traits_certainty < 0.8:
		add(Kit.dim(Kit.t("ui.traits.uncertain", {"p": I18n.percent(p.traits_certainty, 0)})))
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 26)
	for k in p.traits:
		grid.add_child(Kit.wide(Kit.meter(Kit.t("trait." + k), p.traits[k], Color(Look.BLUE, 0.35 + 0.65 * p.traits_certainty))))
	add(grid)
	if p.views != null:
		section(Kit.t("ui.views"))
		add(Compass.of(p.views))
	if not p.family.is_empty():
		section(Kit.t("ui.family"))
		for f in p.family:
			var n: Control = Kit.entity(f.person, f.name) if f.person != null else Kit.text(f.name)
			add(Kit.row([Kit.wide(n), Kit.text(f.relation + ("" if f.alive else " †"), 14, Look.TEXT_DIM)]))
	if not p.ties.is_empty():
		section(Kit.t("ui.ties"))
		for t in p.ties.slice(0, 14):
			add(Kit.row([Kit.wide(Kit.entity(t.other, t.name)), Kit.text(t.text + (" · " + Kit.t("ui.secret") if t.secret else ""), 14, Look.TEXT_DIM), Kit.signed_bar(t.strength, 70)]))
	if not p.secrets.is_empty():
		section(Kit.t("ui.secrets"))
		for s in p.secrets:
			add(Kit.row([Kit.para(s.text + (" (%s)" % Kit.t("ui.fake") if s.fake else ""), 15), Panels.act("people.blackmail", {"person": args.person, "secret": int(s.index)}, Kit.t("ui.use")) if not s.public else Kit.text(Kit.t("ui.public"), 14, Look.TEXT_DIM)]))
	if not p.memories.is_empty():
		section(Kit.t("ui.memories"))
		for m in p.memories:
			add(Kit.row([Kit.para(m.text, 15), Kit.text(I18n.date(int(m.date)), 13, Look.TEXT_DIM), Kit.signed_bar(m.weight, 60)]))
	for f in p.get("findings", []):
		add(Kit.para(f.text, 15, Look.AMBER))

func _skills(p: Dictionary) -> void:
	section(Kit.t("ui.skills"))
	var sure := clampf(1.0 - p.skills_error * 4.0, 0.0, 1.0)
	if p.skills_error > 0.015:
		add(Kit.dim(Kit.t("ui.skills.error", {"p": I18n.num(p.skills_error * 100.0, 0)})))
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 26)
	for s in p.skills:
		grid.add_child(Kit.wide(Kit.meter(str(s.name), s.value, Color(Look.AMBER, 0.4 + 0.6 * sure), "", "skill." + str(s.id), str(args.person))))
	add(grid)
	var b: Variant = p.get("basis")
	if b == null:
		return
	add(Kit.para(Kit.t("ui.skills.basis", {"school": b.school_name, "subject": b.subject_name}), 15, Look.TEXT_DIM))
	for x in b.posts:
		add(Kit.row([Kit.wide(Kit.term(str(x.name), "office." + str(x.office), 15)), Kit.text(Kit.t("ui.skills.months_now" if x.now else "ui.skills.months", {"n": int(x.months)}), 14, Look.TEXT_DIM), Kit.fixed(Kit.number(I18n.percent(x.ability, 0)), 52)]))

func _reasons(list: Array) -> Control:
	var c := Kit.col(5)
	for r in list:
		var t := Kit.col(0)
		t.add_child(Kit.para(r.text, 15, Look.TEXT if r.known else Look.TEXT_DIM))
		if r.get("cause_text") != null:
			t.add_child(Kit.dim("← " + str(r.cause_text), 13))
		c.add_child(Kit.row([t, Kit.signed_bar(r.value, 80), Kit.number(Kit.signed(r.value), Look.score(signf(r.value)))]))
	return c

func _network() -> void:
	var n: Variant = await get_data("people.network", {"entity": args.person, "depth": 2, "limit": 34})
	if n == null:
		return
	add(Kit.dim(Kit.t("ui.network.about")))
	var g := NetworkGraph.new()
	g.custom_minimum_size.y = 560
	add(g)
	g.show_network(n)
	g.picked.connect(func(id: String) -> void: Game.open_panel.emit("entity", {"id": id}))

func _conversations() -> void:
	var list: Variant = await get_data("people.conversations")
	if list == null:
		return
	if list.is_empty():
		add(Kit.dim(Kit.t("ui.no_talks"), 15))
	for t in list:
		var c := Kit.col(4)
		c.add_child(Panels.person_row(t.person, Kit.button(Kit.t("ui.open"), func() -> void: Game.open_panel.emit("talk", {"person": t.person.id}))))
		if t.last != null:
			c.add_child(Kit.dim(str(t.last.text).left(160)))
		add(Kit.card(c))

func _media() -> void:
	var list: Variant = await get_data("people.media")
	if list == null:
		return
	for m in list:
		var c := Kit.col(5)
		c.add_child(Kit.row([Kit.wide(Kit.text(m.name, 19, Look.TEXT, Look.serif_bold)), Kit.text(Kit.t("slant." + m.slant), 14, Look.TEXT_DIM)]))
		if m.owner != null:
			c.add_child(Kit.row([Kit.text(Kit.t("ui.owner"), 14, Look.TEXT_DIM), Kit.entity(m.owner, m.owner_name, 15)]))
		c.add_child(Kit.meter(Kit.t("ui.reach"), m.reach))
		c.add_child(Kit.meter(Kit.t("ui.independence"), m.independence))
		for q in m.inquiries:
			c.add_child(Kit.row([Kit.para(Kit.t("ui.inquiry", {"about": q.about_name}), 15, Look.AMBER), Panels.act("people.kill_story", {"media": m.id, "story": int(q.story)})]))
		for j in m.journalists.slice(0, 6):
			c.add_child(Panels.person_row(j))
		add(Kit.card(c))
