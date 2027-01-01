class_name CompendiumPage
extends RefCounted

const KINDS := ["all", "concept", "policy", "law", "matter", "action"]
const SHOWN := 60
const LIST := 430.0
const UNDER := 160.0
const PLAIN := {"ą": "a", "ć": "c", "ę": "e", "ł": "l", "ń": "n", "ó": "o", "ś": "s", "ź": "z", "ż": "z"}
static var _find := ""
static var _kind := "all"
static var _marks := RegEx.create_from_string("\\[\\[[^|\\]]*\\|?([^\\]]*)\\]\\]")

static func fill(p: PanelBase) -> void:
	var ask := {"lang": I18n.lang}
	for k: String in ["event", "law"]:
		if p.args.has(k):
			ask[k] = int(p.args[k])
	var d: Variant = await p.get_data("guide.index", ask)
	if d == null:
		return
	var bound: bool = ask.size() > 1
	if bound:
		p.add(Cards.skip(Kit.para(Kit.t("guide.compendium.of", {"name": str(d.of)}), 17, Look.TEXT, Look.ui_bold)))
		p.add(Cards.skip(Kit.flow([Kit.button(Kit.t("guide.compendium.whole"), func() -> void: Game.open_panel.emit("guide", {"tab": "compendium"}))])))
		if d.entries.is_empty():
			p.add(Poster.note(Kit.t("guide.compendium.none")))
			return
	var list: Array = d.entries.map(func(x: Dictionary) -> Dictionary: return x.merged({"key": _fold(str(x.name)), "words": _fold(str(x.family) + " " + _marks.sub(str(x.about), "$1", true))}))
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return str(a.key).naturalnocasecmp_to(str(b.key)) < 0)
	var left := Kit.col(10)
	var right := Kit.col(10)
	var found := Kit.col(2)
	var open := func(id: String) -> void: _entry(p, right, id)
	var show := func() -> void: _results(found, list, "" if bound else _find, "all" if bound else _kind, open)
	if not bound:
		var find := LineEdit.new()
		find.placeholder_text = Kit.t("guide.compendium.find")
		find.text = _find
		find.clear_button_enabled = true
		find.text_changed.connect(func(s: String) -> void:
			_find = s
			show.call())
		left.add_child(Cards.skip(find))
		left.add_child(_kinds(show))
	left.add_child(Kit.scroll(found))
	show.call()
	_stand(p, Kit.row([Poster.hold(left, LIST), Kit.wide(Kit.scroll(right))], 28))
	var first := str(p.args.get("entry", ""))
	if first == "" and bound:
		first = str(list[0].id)
	if first != "":
		await _entry(p, right, first)
	else:
		right.add_child(Cards.skip(Kit.para(Kit.t("guide.compendium.about"), 16, Look.TEXT_DIM)))

static func _stand(p: PanelBase, both: Control) -> void:
	var pad := p.body.get_parent() as Control
	for c: Control in [pad, p.body, both]:
		c.size_flags_vertical = Control.SIZE_EXPAND_FILL
	p.add(both)

static func _fold(s: String) -> String:
	var out := s.to_lower()
	for k: String in PLAIN:
		out = out.replace(k, PLAIN[k])
	return out

static func _kinds(show: Callable) -> Control:
	var pick := OptionButton.new()
	for k: String in KINDS:
		pick.add_item(Kit.t("guide.kind." + k))
	pick.select(maxi(0, KINDS.find(_kind)))
	pick.item_selected.connect(func(i: int) -> void:
		_kind = KINDS[i]
		show.call())
	return Cards.skip(pick)

static func _results(c: Container, list: Array, find: String, kind: String, open: Callable) -> void:
	Kit.clear(c)
	var words := _fold(find).split(" ", false)
	var named: Array = []
	var told: Array = []
	for x: Dictionary in list:
		if kind != "all" and str(x.kind) != kind:
			continue
		if _has(str(x.key), words):
			named.append(x)
		elif _has(str(x.key) + " " + str(x.words), words):
			told.append(x)
	named.append_array(told)
	c.add_child(Cards.skip(Kit.text(I18n.count("guide.compendium.found", named.size(), {"n": I18n.num(named.size())}), 14, Look.TEXT_DIM)))
	for x: Dictionary in named.slice(0, SHOWN):
		var b := Kit.link(Poster.capital(str(x.name)), func() -> void: open.call(str(x.id)), 15)
		b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		var under := str(x.family) if str(x.family) != "" else Kit.t("guide.kind.one." + str(x.kind))
		c.add_child(Cards.skip(Kit.row([Kit.wide(b), Poster.hold(Kit.text(Poster.capital(under), 13, Look.TEXT_DIM), UNDER)], 8)))
	if named.size() > SHOWN:
		c.add_child(Cards.skip(Kit.para(Kit.t("guide.compendium.more"), 14, Look.TEXT_DIM)))

static func _has(text: String, words: PackedStringArray) -> bool:
	for w: String in words:
		if not text.contains(w):
			return false
	return true

static func _entry(p: PanelBase, c: Container, id: String) -> void:
	c.set_meta("entry", id)
	var r: Dictionary = await Net.ask("guide.entry", {"id": id, "lang": I18n.lang})
	if not is_instance_valid(c) or not c.is_inside_tree() or c.get_meta("entry") != id:
		return
	Kit.clear(c)
	if not r.ok:
		c.add_child(Cards.skip(Kit.para(I18n.error(str(r.error)), 15, Look.AMBER)))
		return
	var d: Dictionary = r.result
	var inner := Kit.col(8)
	CardBody.build(inner, d.card.merged({"topic": id}), "", "")
	c.add_child(Cards.skip(inner))
	var again := func(to: String) -> void: _entry(p, c, to)
	if not d.kin.is_empty():
		c.add_child(Kit.heading(Kit.t("guide.compendium.kin")))
		c.add_child(Cards.skip(Kit.flow(d.kin.map(func(x: Dictionary) -> Control: return Kit.link(Poster.capital(str(x.name)), func() -> void: again.call(str(x.id)), 15)), 16)))
	if int(d.given) > 0:
		c.add_child(Cards.skip(Kit.para(I18n.count("guide.compendium.given", int(d.given), {"n": int(d.given)}), 15)))
	if not d.laws.is_empty():
		c.add_child(Kit.heading(Kit.t("guide.compendium.laws")))
		for x: Dictionary in d.laws:
			c.add_child(Cards.attach(_dated(x, func() -> void: Game.open_panel.emit("law", {"tab": "laws"})), "law/%d" % int(x.id)))
	if not d.events.is_empty():
		c.add_child(Kit.heading(Kit.t("guide.compendium.events")))
		for x: Dictionary in d.events:
			c.add_child(Cards.skip(_dated(x, func() -> void: Game.open_panel.emit("guide", {"tab": "compendium", "event": int(x.id)}))))

static func _dated(x: Dictionary, f: Callable) -> Control:
	var b := Kit.link(str(x.title), f, 15)
	b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return Kit.row([Kit.wide(b), Kit.text(I18n.date(int(x.date)), 13, Look.TEXT_DIM)], 10)

static func door(args: Dictionary, size := 14) -> Button:
	return Kit.link(Kit.t("guide.compendium.open"), func() -> void: Game.open_panel.emit("guide", args.merged({"tab": "compendium"})), size)
