class_name Matter
extends RefCounted

const SIDE := 212.0
const WIDE := 1120.0

static func photo(who: Dictionary, side: float) -> Control:
	var f := PanelContainer.new()
	var s := Look.box(Look.TEXT, Color.TRANSPARENT, 0, 8)
	f.add_theme_stylebox_override("panel", s)
	f.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	f.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	f.add_child(Portrait.of(who, side - 16.0))
	return f

static func _asker(x: Dictionary) -> Control:
	var c := Kit.col(8)
	c.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	c.custom_minimum_size.x = SIDE
	if x.who != null:
		c.add_child(photo(x.who, SIDE))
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
	if str(x.text) != "":
		words.add_child(Cards.rich(x.text, 18))
	for s in x.details + x.why:
		words.add_child(_known(str(s)))
	words.add_child(Kit.gap(2))
	var due := Kit.row([Months.of(int(x.left), 6), Kit.term(Kit.t("ui.matters.due", {"date": I18n.date(int(x.due))}), "cabinet_call/" + str(x.id), 15, Look.RED if x.left <= 1 else Look.TEXT, Look.ui_bold)], 10)
	words.add_child(due)
	words.add_child(Kit.para(Kit.t("shell.matter.lapse", {"what": str(x.lapse)}), 15, Look.TEXT_DIM))
	if x.room != null:
		words.add_child(Kit.flow([Kit.button(Kit.t("ui.inbox.room." + str(x["class"])), func() -> void: CallSheet.enter(x), x.replies.size() < 2)]))
	var c := Kit.col(22)
	c.add_child(Kit.row([_asker(x), Kit.wide(words)], 28))
	var g := GridContainer.new()
	g.columns = mini(3, maxi(1, x.replies.size())) if x.replies.size() != 4 else 4
	g.add_theme_constant_override("h_separation", 12)
	g.add_theme_constant_override("v_separation", 12)
	g.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for r in x.replies:
		g.add_child(_choice(x, r, done))
	c.add_child(g)
	return c

static func _known(s: String) -> Control:
	for side: String in ["pro", "con"]:
		for l: String in Kit.t("shell.matter." + side).split("|"):
			if s.begins_with(l):
				return Poster.reason(Reins.first(RichCard.plain(s.trim_prefix(l))), 0.05 if side == "pro" else -0.05, 14.0)
	return Cards.rich(s, 15, Look.TEXT)

static func _price(sign: String, words: String, topic: String) -> Control:
	return Cards.attach(Kit.row([Sign.of(sign, 22), Kit.text(words, 18, Look.TEXT, Look.ui_bold), Kit.text(Kit.t("shell.price." + sign), 13, Look.TEXT_DIM)], 7), topic)

static func _choice(x: Dictionary, r: Dictionary, done: Callable) -> Control:
	var c := Kit.col(10)
	c.add_child(Kit.para(str(r.name), 22, Look.TEXT, Look.hero))
	if x.advice != null and str(x.advice.reply) == str(r.id):
		var by := Kit.row([], 8)
		if x.advice.who != null:
			by.add_child(Medallion.of(x.advice.who, 26))
		by.add_child(Kit.para(Kit.t("ui.inbox.advised", {"who": x.advice.who.name if x.advice.who != null else Kit.t("ui.inbox.staff")}), 13, Look.TEXT_DIM))
		c.add_child(by)
	var cost := Kit.flow([], 18)
	if r.preview != null and str(r.action) != "":
		var v: Dictionary = r.preview
		if float(v.cost.capital) > 0.0:
			cost.add_child(_price("stamp", I18n.num(v.cost.capital, 0), "capital"))
		if float(v.cost.money) > 0.0:
			cost.add_child(_price("coins", I18n.local(v.cost.money), "treasury"))
		if float(v.cost.covert) > 0.0:
			cost.add_child(_price("shield", I18n.num(v.cost.covert, 0), "covert"))
		if v.success != null:
			cost.add_child(_price("ballot", I18n.percent(v.success, 0), ""))
	if cost.get_child_count() == 0:
		cost.add_child(Kit.text(Kit.t("shell.matter.free"), 15, Look.TEXT_DIM))
	for k: Control in cost.get_children():
		k.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	c.add_child(cost)
	var why: Array = r.reasons.duplicate()
	why.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.value) > float(b.value))
	var list := Kit.col(5)
	for y in why:
		var line := Poster.reason(str(y.text), float(y.value), 15.0)
		if line:
			list.add_child(line)
	c.add_child(list)
	if r.preview != null:
		_effects(c, r.preview)
	if r.blocked != null:
		c.add_child(Kit.para(I18n.error(str(r.blocked)), 13, Look.RED))
	var space := Kit.fill()
	space.size_flags_vertical = Control.SIZE_EXPAND_FILL
	c.add_child(space)
	var b := Kit.button(Kit.t("shell.matter.choose"), func() -> void:
		var out: Dictionary = await Game.act("cabinet.decide", {"call": x.id, "reply": r.id})
		if out.ok:
			done.call(), true)
	b.disabled = not Game.can_act() or Game.busy or r.blocked != null
	b.custom_minimum_size.y = 42
	Sound.mark(b, "")
	c.add_child(b)
	var card := Kit.card(c)
	card.size_flags_vertical = Control.SIZE_FILL
	return card

static func _effects(c: VBoxContainer, v: Dictionary) -> void:
	for w in v.warnings:
		c.add_child(Kit.para(str(I18n.t(w)), 13, Look.RED))
	for k in v.effects:
		if k == "private_cost" or absf(float(v.effects[k])) < 0.0005:
			continue
		var good := float(v.effects[k]) > 0.0
		c.add_child(Kit.row([Sign.of("up" if good else "down", 12, Look.TEXT_DIM), Kit.para(ActionForm.effect_name(k), 13, Look.TEXT_DIM), Kit.number(Kit.signed(v.effects[k], absf(float(v.effects[k])) < 5.0), Look.TEXT_DIM, 13)], 8))
	for side in ["winners", "losers"]:
		if v[side].is_empty():
			continue
		var f := Kit.flow([Kit.text(Kit.t("ui." + side), 13, Look.TEXT_DIM)], 8)
		for y in v[side].slice(0, 4):
			var e := Kit.entity(y[0], "…", 13)
			Panels.name_later(e, y[0])
			f.add_child(e)
		c.add_child(f)
