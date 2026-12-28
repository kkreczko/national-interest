class_name CallSheet
extends RefCounted

static func asker(x: Dictionary, size := 46, night := false) -> Control:
	var c := Kit.col(0)
	var ink := Look.IVORY if night else Look.TEXT
	var dim := Look.IVORY_DIM if night else Look.TEXT_DIM
	var face: Control = null
	if x.who != null:
		face = Portrait.of(x.who, size)
	elif x.asks != null and str(x.asks.ref).begins_with("country:"):
		face = Panels.swatch(int(str(x.asks.ref).get_slice(":", 1)), size)
	var both: bool = x.who != null and x.asks != null and str(x.who.ref) != str(x.asks.ref)
	if x.who != null:
		c.add_child(Kit.text(str(x.who.name), 16, ink) if night else Kit.entity(str(x.who.ref), str(x.who.name), 16))
	elif x.asks != null:
		c.add_child(Kit.text(str(x.asks.name), 16, ink) if night else Kit.entity(str(x.asks.ref), str(x.asks.name), 16))
	c.add_child(Kit.term(str(x.asks.name), str(x.asks.ref), 13, dim) if both else Kit.term(str(x.class_name), "cabinet_class." + str(x["class"]), 13, dim))
	c.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return Kit.row([face, c], 10) if face else c

static func due(x: Dictionary) -> Label:
	return Kit.term(Kit.t("ui.matters.due", {"date": I18n.date(int(x.due))}), "cabinet_call/" + str(x.id), 14, Look.RED if x.left <= 1 else Look.AMBER)

static func enter(x: Dictionary) -> void:
	Game.open_panel.emit(str(x.room.panel), x.room.args)

static func _answer(x: Dictionary, r: Dictionary, done: Callable) -> Control:
	var c := Kit.col(6)
	var b := Kit.button(str(r.name), func() -> void:
		var out: Dictionary = await Game.act("cabinet.decide", {"call": x.id, "reply": r.id})
		if out.ok:
			done.call(), true)
	b.disabled = not Game.can_act() or Game.busy or r.blocked != null
	Sound.mark(b, "")
	var head := Kit.flow([b], 14)
	c.add_child(head)
	if x.advice != null and str(x.advice.reply) == str(r.id):
		head.add_child(Kit.text(Kit.t("ui.inbox.advised", {"who": x.advice.who.name if x.advice.who != null else Kit.t("ui.inbox.staff")}), 14, Look.BLUE))
	if r.blocked != null:
		c.add_child(Kit.para(I18n.error(str(r.blocked)), 14, Look.RED))
	if r.preview != null and str(r.action) != "":
		ActionForm.fill_preview(c, r.preview)
	if not r.reasons.is_empty():
		c.add_child(Kit.text(Kit.t("ui.inbox.weighs"), 14, Look.TEXT_DIM))
		c.add_child(Reins.weighing(r.reasons))
	return Kit.card(c)

static func build(x: Dictionary, done: Callable) -> Control:
	if Look.look == "d":
		return Matter.build(x, done)
	var c := Kit.col(9)
	c.add_child(Kit.row([Kit.wide(asker(x)), due(x)]))
	c.add_child(Kit.para(RichCard.plain(str(x.title)), 21, Look.TEXT, Look.ui_bold))
	if str(x.text) != "":
		c.add_child(Cards.rich(x.text))
	for s in x.details:
		c.add_child(Kit.para("– " + str(s), 14, Look.TEXT_DIM))
	if not x.why.is_empty():
		c.add_child(Kit.text(Kit.t("ui.inbox.why"), 14, Look.TEXT, Look.ui_bold))
		for s in x.why:
			c.add_child(Kit.para("– " + RichCard.plain(str(s)), 14, Look.TEXT_DIM))
	for r in x.replies:
		c.add_child(_answer(x, r, done))
	var last := Kit.flow([], 8)
	if x.room != null:
		last.add_child(Kit.button(Kit.t("ui.inbox.room." + str(x["class"])), func() -> void: enter(x), x.replies.size() < 2))
	if x.who != null and str(x["class"]) != "battle":
		last.add_child(Kit.button(Kit.t("ui.inbox.talk"), func() -> void: Game.open_panel.emit("talk", {"person": x.who.ref})))
	if last.get_child_count() > 0:
		c.add_child(last)
	c.add_child(Kit.para(Kit.t("ui.inbox.lapse", {"date": I18n.date(int(x.due)), "what": Reins.first(str(x.lapse))}), 14, Look.AMBER))
	return c
