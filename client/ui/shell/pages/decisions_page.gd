class_name DecisionsPage
extends RefCounted

const TABS := ["decide_now", "decide_state", "decide_law", "decide_money", "decide_economy", "decide_society", "decide_world", "decide_force", "decide_private"]
const ELSEWHERE := {"country": "world", "region": "state", "crisis": "state"}
static var _find := ""
static var _free := false

static func field(x: Dictionary) -> String:
	var page := str(x.get("page", ""))
	var at := Book.find(page.get_slice("/", 0), page.get_slice("/", 1) if page.contains("/") else "")
	return "decide_" + str(at[0].id if not at.is_empty() else ELSEWHERE.get(page.get_slice("/", 0), "state"))

static func fill(p: PanelBase, tab: String) -> void:
	if tab == TABS[0]:
		await _now(p)
		return
	var now := p.serial()
	var got: Array = await Way.actions()
	if not p.is_inside_tree() or now != p.serial():
		return
	var all: Array = got[1].map(func(x: Dictionary) -> Dictionary: return x.merged({"key": CompendiumPage._fold("%s %s" % [x.title, x.get("text", "")])}))
	var box := Kit.col(12)
	var show := func() -> void: _show(box, all, tab)
	var find := LineEdit.new()
	find.placeholder_text = Kit.t("decisions.find", {"n": all.size()})
	find.text = _find
	find.clear_button_enabled = true
	find.text_changed.connect(func(s: String) -> void:
		_find = s
		show.call())
	var free := CheckButton.new()
	free.text = Kit.t("decisions.free")
	free.set_pressed_no_signal(_free)
	free.toggled.connect(func(on: bool) -> void:
		_free = on
		show.call())
	p.add(Cards.skip(Kit.para(Kit.t("decisions.about"), 15, Look.TEXT_DIM)))
	p.add(Kit.row([Kit.wide(Cards.skip(find)), Cards.skip(free)], 14))
	p.add(box)
	show.call()

static func _show(box: Container, all: Array, tab: String) -> void:
	Kit.clear(box)
	var words := CompendiumPage._fold(_find).split(" ", false)
	var pages := {}
	for x: Dictionary in all:
		if words.is_empty() and field(x) != tab or not CompendiumPage._has(str(x.key), words) or _free and x.get("blocked") != null:
			continue
		var page := str(x.get("page", ""))
		if not pages.has(page):
			pages[page] = []
		pages[page].append(x)
	if pages.is_empty():
		box.add_child(Cards.skip(Kit.para(Kit.t("decisions.none"), 15)))
	for page: String in _order(pages.keys()):
		_block(box, page, pages[page])

static func _order(pages: Array) -> Array:
	var all: Array = []
	for d: Dictionary in Book.DOMAINS:
		for a: Dictionary in d.areas:
			for t: String in a.tabs:
				all.append("%s/%s" % [a.of, t])
	return all.filter(func(k: String) -> bool: return k in pages) + pages.filter(func(k: String) -> bool: return k not in all)

static func _block(box: Container, page: String, list: Array) -> void:
	var free := list.filter(func(x: Dictionary) -> bool: return x.get("blocked") == null).size()
	box.add_child(Kit.rule())
	var tab := page.get_slice("/", 1) if page.contains("/") else ""
	var head: Control = Kit.link(Kit.t("tab." + tab), func() -> void: Way.to({"page": page}), 18) if tab != "" else Kit.text(Kit.t("decisions.sudden"), 18, Look.TEXT, Look.ui_bold)
	if tab != "":
		head.add_theme_font_override("font", Look.ui_bold)
	box.add_child(Cards.skip(Kit.row([head, Kit.fill(), Kit.text(Kit.t("decisions.count", {"free": free, "n": list.size()}), 14, Look.TEXT_DIM)], 10)))
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return str(a.title).naturalnocasecmp_to(str(b.title)) < 0)
	_pairs(box, Deed.sorted(list))

static func _pairs(box: Container, list: Array) -> void:
	for i in range(0, list.size(), 2):
		var r := Kit.row([Kit.wide(Deed.of(list[i])), Kit.wide(Deed.of(list[i + 1]) if i + 1 < list.size() else Control.new())], 6)
		for c: Control in r.get_children():
			c.size_flags_stretch_ratio = 1.0
			c.custom_minimum_size.x = 0.0
		box.add_child(r)

static func _now(p: PanelBase) -> void:
	var now := p.serial()
	var told: Array = await Way.alerts()
	if not p.is_inside_tree() or now != p.serial():
		return
	var g: Variant = await p.get_data("cabinet.inbox")
	if g == null:
		return
	var calls: Array = g.calls
	var n: int = calls.size()
	p.add(Cards.skip(Poster.lead(str(n), I18n.count("decisions.waits", n) if n > 0 else Kit.t("decisions.quiet"))))
	if not told[1].is_empty():
		p.add(Poster.note(Kit.t("ui.inbox.signals", {"n": told[1].size()})))
	if not calls.is_empty():
		p.section(Kit.t("decisions.desk"))
		for x: Dictionary in calls:
			p.add(_wait(Desk.face(x, 46), str(x.title), "\n".join([Desk.asker(x)] + Desk.said(x).map(func(s: Array) -> String: return s[0])), "", func() -> void: Game.open_panel.emit("inbox", {"call": x.id})))
	if not told[1].is_empty():
		p.section(Kit.t("decisions.alerts"))
		told[1].sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return float(a.weight) > float(b.weight))
		for x: Dictionary in told[1]:
			p.add(_wait(Alerts.sign_of(x, 30.0), str(x.title), str(x.get("text", "")), Book.place(str(x.open.page)) if x.get("open") is Dictionary else "", func() -> void: Way.to(x.open)))

static func _wait(mark: Control, title: String, text: String, place: String, go: Callable) -> Control:
	var d := Deed.of({"id": "", "title": title, "text": text, "run": go, "mark": mark, "foot": place, "full": true})
	return d
