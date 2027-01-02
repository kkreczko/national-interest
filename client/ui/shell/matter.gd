class_name Matter
extends RefCounted

const SIDE := 212.0
const WIDE := 1120.0
const AIMS := {"security": "shield", "wealth": "coins", "stability": "pillar", "prestige": "globe", "ideology": "paper", "survival": "seat", "growth": "growth", "power": "hand", "priority": "stamp", "own_interest": "case"}

static func _asker(x: Dictionary) -> Control:
	var c := Kit.col(8)
	c.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	c.custom_minimum_size.x = SIDE
	if x.who != null:
		c.add_child(Posts.plate(x.who, SIDE, Posts.abroad(x)))
	elif x.asks != null and str(x.asks.ref).begins_with("country:"):
		c.add_child(Panels.swatch(int(str(x.asks.ref).get_slice(":", 1)), SIDE))
	else:
		c.add_child(Sign.of("state", 120))
	var names := Kit.col(0)
	if x.who != null:
		names.add_child(Kit.term(str(x.who.name), str(x.who.ref), 18, Look.TEXT, Look.ui_bold))
	names.add_child(Kit.term(Desk.whose(x), str(x.asks.ref) if x.asks != null else "cabinet_class." + str(x["class"]), 15, Look.TEXT_DIM))
	c.add_child(names)
	if x.who != null and str(x["class"]) != "battle":
		c.add_child(Kit.button(Kit.t("ui.inbox.talk"), func() -> void: Game.open_panel.emit("talk", {"person": x.who.ref})))
	return c

static func build(x: Dictionary, done: Callable) -> Control:
	var words := Kit.col(10)
	words.add_child(Kit.para(RichCard.plain(str(x.title)), Look.scale("title", 32), Look.TEXT, Look.hero))
	if str(x.text) != "" and str(x.text) != str(x.title):
		words.add_child(Cards.rich(x.text, 18))
	var known := Kit.col(8)
	var law: Array = x.details + ([Desk.budget(x.effects)] if Desk.budget(x.effects) != "" else [])
	for part: Array in [["law", law], ["now", x.now], ["stakes", x.stakes], ["known", x.why]]:
		if part[1].is_empty():
			continue
		if known.get_child_count() > 0:
			known.add_child(Kit.gap(4))
		known.add_child(Kit.text(Kit.t("council.part." + part[0]), 13, Look.TEXT_DIM, Look.ui_medium))
		for s in part[1]:
			known.add_child(_known(str(s)))
	if x.room != null:
		known.add_child(Kit.flow([Kit.button(Kit.t("ui.inbox.room." + (str(x.room.args.tab) if str(x.room.args.get("tab", "")) in ["talks", "mandate"] else str(x["class"]))), func() -> void: CallSheet.enter(x), x.replies.size() < 2)]))
	if not x.see.is_empty():
		known.add_child(Kit.flow(x.see.map(func(v: Dictionary) -> Control: return Kit.link(Kit.t("council.see", {"page": I18n.t("tab." + str(v.args.tab))}), func() -> void: Game.open_panel.emit(str(v.panel), v.args), 15))))
	words.add_child(Kit.gap(2))
	words.add_child(Kit.row([Kit.wide(known, 1.5), Kit.wide(_term(x), 1.0)], 32))
	var c := Kit.col(20)
	c.add_child(Kit.row([_asker(x), Kit.wide(words)], 28))
	var many: int = x.replies.size()
	var g := GridContainer.new()
	g.columns = many if many <= 4 else 3
	g.add_theme_constant_override("h_separation", 14)
	g.add_theme_constant_override("v_separation", 14)
	g.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for r in x.replies:
		g.add_child(_choice(x, r, done, many > 3))
	c.add_child(g)
	if x.proposal != null:
		c.add_child(Amend.of(x.proposal, done))
	return c

static func _term(x: Dictionary) -> Control:
	var turns := int(x.left) / maxi(Inbox.turn(), 1) + 1
	var last := turns <= 1
	var c := Kit.col(8)
	c.add_child(Kit.row([Count.of([["leaf", Look.fill(Look.RED) if last else Look.TEXT, mini(turns, 8)]], 32.0, 38.0, mini(turns, 8))], 0))
	c.add_child(Kit.para(Kit.t("shell.matter.last") if last else Kit.t("shell.matter.turns", {"n": turns}), 18, Look.RED if last else Look.TEXT, Look.ui_bold))
	c.add_child(Kit.term(Kit.t("ui.matters.due", {"date": I18n.date(int(x.due))}), "cabinet_call/" + str(x.id), 15, Look.TEXT))
	c.add_child(Kit.para(Kit.t("shell.matter.lapse", {"what": str(x.lapse)}), 15, Look.TEXT_DIM))
	return c

static func _known(s: String) -> Control:
	for side: String in ["pro", "con"]:
		for l: String in Kit.t("shell.matter." + side).split("|"):
			if s.begins_with(l):
				return Poster.reason(Reins.first(RichCard.plain(s.trim_prefix(l))), 0.05 if side == "pro" else -0.05, 14.0)
	return Cards.rich(Poster.capital(s), 15, Look.TEXT)

static func act(r: Dictionary) -> String:
	var key := "shell.act.%s.%s" % [r.action, r.id]
	return Kit.t(key) if I18n.has(key) else str(r.name)

static func _price(sign: String, words: String, topic: String, tight := false) -> Control:
	var said := Kit.col(-4)
	said.add_child(Kit.text(words, 24 if tight else 32, Look.TEXT, Look.hero))
	said.add_child(Kit.text(Kit.t("shell.price." + sign), 13, Look.TEXT_DIM))
	return Cards.attach(Kit.row([Sign.of(sign, 32) if tight else _wide(Sign.of(sign, 48)), said], 12), topic)

static func _wide(s: Sign) -> Sign:
	s.custom_minimum_size.x = maxf(s.custom_minimum_size.x, 48.0)
	return s

static func _choice(x: Dictionary, r: Dictionary, done: Callable, tight: bool) -> Control:
	var b := Kit.button(act(r), func() -> void:
		var out: Dictionary = await Game.act("cabinet.decide", {"call": x.id, "reply": r.id})
		if out.ok:
			done.call(), true)
	b.disabled = not Game.can_act() or Game.busy or r.blocked != null
	b.custom_minimum_size.y = 58
	b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	b.add_theme_font_override("font", Look.hero)
	b.add_theme_font_size_override("font_size", 18 if tight else 22)
	Sound.mark(b, "")
	var c := Kit.col(14)
	if x.advice != null and str(x.advice.reply) == str(r.id):
		var by := Kit.row([], 8)
		if x.advice.who != null:
			by.add_child(Posts.token(x.advice.who, 32))
		by.add_child(Kit.para(Kit.t("ui.inbox.advised", {"who": x.advice.who.name if x.advice.who != null else Kit.t("ui.inbox.staff")}), 15, Look.TEXT, Look.ui_medium))
		c.add_child(by)
	var cost := Kit.flow([], 24)
	if r.preview != null and str(r.action) != "":
		var v: Dictionary = r.preview
		if float(v.cost.capital) >= 0.5:
			cost.add_child(_price("stamp", I18n.num(v.cost.capital, 0), "capital", tight))
		if float(v.cost.money) > 0.0:
			cost.add_child(_price("coins", I18n.local(v.cost.money), "treasury", tight))
		if float(v.cost.covert) > 0.0:
			cost.add_child(_price("shield", I18n.num(v.cost.covert, 0), "covert", tight))
		if v.success != null:
			cost.add_child(_price("ballot", I18n.percent(v.success, 0), "", tight))
	if cost.get_child_count() == 0:
		var free := Kit.text(Kit.t("shell.matter.free"), 18, Look.TEXT_DIM, Look.ui_medium)
		free.custom_minimum_size.y = 32 if tight else 48
		cost.add_child(free)
	for k: Control in cost.get_children():
		k.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	c.add_child(cost)
	for s in r.says:
		c.add_child(Cards.rich(str(s), 15, Look.TEXT))
	var why: Array = r.reasons.duplicate()
	why.sort_custom(func(p: Dictionary, q: Dictionary) -> bool: return float(p.value) > float(q.value))
	var list := Kit.col(8)
	for y in why:
		if absf(float(y.value)) >= 0.0005:
			list.add_child(_change(y, tight))
	c.add_child(list)
	if r.preview != null:
		_effects(c, r.preview, r.says.is_empty())
		if Game.mode() == "play" and str(r.action) != "" and (x.proposal == null or str(r.id) == "yes"):
			c.add_child(Expect.of({"action": x.proposal.action, "params": x.proposal.params} if x.proposal != null else {"action": r.action, "params": r.params}, true))
	if r.blocked != null:
		c.add_child(Kit.para(I18n.error(str(r.blocked)), 15, Look.RED))
	var under := MarginContainer.new()
	for side: Array in [["margin_left", 18], ["margin_right", 18], ["margin_top", 2], ["margin_bottom", 18]]:
		under.add_theme_constant_override(side[0], side[1])
	under.add_child(c)
	var all := Kit.col(14)
	all.add_child(b)
	all.add_child(under)
	var card := PanelContainer.new()
	card.add_theme_stylebox_override("panel", Look.box(Look.CARD, Color.TRANSPARENT, 0, 0))
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	card.size_flags_vertical = Control.SIZE_FILL
	card.add_child(all)
	return card

static func _change(y: Dictionary, tight := false) -> Control:
	var v := float(y.value)
	var many := Poster.weigh(v)
	var signs := Count.of([["plus" if v > 0.0 else "minus", Look.GREEN if v > 0.0 else Look.fill(Look.RED), many]], 14.0 if tight else 20.0, 17.0 if tight else 24.0, 3)
	signs.custom_minimum_size.x = 48.0 if tight else 72.0
	signs.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	var said := Kit.para(str(y.text), 15 if tight else 18, Look.TEXT)
	said.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return Kit.row([Sign.of(AIMS.get(str(y.key), "state"), 22) if tight else _wide(Sign.of(AIMS.get(str(y.key), "state"), 32)), signs, said], 8 if tight else 12)

static func _effects(c: VBoxContainer, v: Dictionary, figures: bool) -> void:
	for w in v.warnings:
		c.add_child(Kit.para(str(I18n.t(w)), 13, Look.RED))
	for k in v.effects if figures else {}:
		if k in ["private_cost", "budget"] or absf(float(v.effects[k])) < 0.0005:
			continue
		var x := float(v.effects[k])
		c.add_child(Kit.row([Sign.of("onward" if Outcome.neutral(k) else "up" if x > 0.0 else "down", 12, Look.TEXT_DIM), Kit.para(ActionForm.effect_name(k), 13, Look.TEXT_DIM), Kit.number(Outcome.say(k, x), Look.TEXT_DIM, 13)], 8))
	for side in ["winners", "losers"]:
		if v[side].is_empty():
			continue
		var f := Kit.flow([Kit.text(Kit.t("ui." + side), 13, Look.TEXT_DIM)], 8)
		for y in v[side].slice(0, 4):
			var e := Kit.entity(y[0], "…", 13)
			Panels.name_later(e, y[0])
			f.add_child(e)
		c.add_child(f)
