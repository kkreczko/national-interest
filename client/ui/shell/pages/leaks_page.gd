class_name LeaksPage
extends RefCounted

const SHOWN := 8

static func web(p: PanelBase) -> void:
	var list: Variant = await p.get_data("people.operations")
	var purse: Variant = await p.get_data("people.purse")
	if list == null:
		return
	await Posts.learn()
	p.add(Poster.note(Kit.t("shell.web.about")))
	var out: Array = list.filter(func(o: Dictionary) -> bool: return not o.insiders.is_empty())
	out.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return (a.published != null) and (b.published == null) if (a.published != null) != (b.published != null) else int(a.op) > int(b.op))
	for o: Dictionary in out.slice(0, SHOWN):
		_affair(p, o)
	var deals: Array = purse.deals.filter(func(d: Dictionary) -> bool: return not d.knows.is_empty()) if purse != null and purse.get("ready", false) else []
	if not deals.is_empty():
		p.section(Kit.t("shell.web.private"))
		p.add(Poster.note(Kit.t("shell.web.private.about")))
		for d: Dictionary in deals.slice(0, SHOWN):
			_deal(p, d)
	if out.is_empty() and deals.is_empty():
		p.add(Poster.note(Kit.t("shell.web.none")))

static func letter(i: int) -> String:
	return char(65 + i % 26)

static func _paper(papers: Array, ref: String, name: String, by: Variant, by_name: Variant) -> int:
	for i in papers.size():
		if papers[i].ref == ref and (papers[i].by == str(by) or by == null):
			return i
	papers.append({"ref": ref, "name": name, "by": str(by) if by != null else "", "by_name": str(by_name) if by_name != null else ""})
	return papers.size() - 1

static func _affair(p: PanelBase, o: Dictionary) -> void:
	var title := Poster.capital(str(o.title if o.title != null else o.text))
	p.section(title)
	var many := 0
	for x: Dictionary in o.insiders:
		many = maxi(many, int(x.version) + 1)
	var bands: Array = []
	for i in many:
		bands.append({"letter": letter(i), "out": o.version_out != null and int(o.version_out) == i})
	var papers: Array = []
	var first := -1
	if o.printed != null:
		first = _paper(papers, str(o.printed.outlet), str(o.printed.outlet_name), o.printed.journalist, o.printed.name)
	var who: Array = []
	var suspects: Array = o.source.people.map(func(x: Variant) -> String: return str(x)) if o.version_out != null else []
	var sure: bool = o.source.kind == "certain"
	for x: Dictionary in o.insiders:
		var hot: bool = str(x.id) in suspects
		var to: Array = []
		for l: Dictionary in x.press:
			var at := _paper(papers, str(l.outlet), str(l.outlet_name), l.journalist, l.name)
			if not (hot and at == first):
				to.append({"paper": at, "leak": false, "doubt": 0.0})
		if hot and first >= 0:
			to.append({"paper": first, "leak": true, "doubt": 1.0 if sure else float(x.suspicion)})
		var about := Kit.t("shell.web.sure") if hot and sure else Kit.t("shell.web.doubt", {"n": I18n.percent(x.suspicion, 0)}) if hot else str(x.get("position", ""))
		who.append({"ref": str(x.id), "who": x, "name": x.name, "about": about, "hot": hot, "band": int(x.version), "to": to, "doubt": float(x.get("suspicion", 0.0))})
	var words := Kit.t("shell.web.quiet", {"date": I18n.date(int(o.started))})
	if o.published != null:
		words = Kit.t("shell.web.out", {"from": I18n.date(int(o.started)), "date": I18n.date(int(o.published))}) + " " + str(o.source.text)
	p.add(Cards.skip(Kit.para(words, 15, Look.RED if o.published != null else Look.TEXT)))
	p.add(_named(Web.of(title, bands, who, papers), title))
	if many > 1:
		for i in many:
			var told: Array = o.insiders.filter(func(x: Dictionary) -> bool: return int(x.version) == i and x.told != null and str(x.told) != "")
			if not told.is_empty():
				p.add(Cards.skip(Kit.para("%s   %s" % [letter(i), str(told[0].told)], 13, Look.RED if bands[i].out else Look.TEXT_DIM)))

static func _deal(p: PanelBase, d: Dictionary) -> void:
	var title := Poster.capital(str(d.name))
	var who: Array = []
	var by := str(d.leaker.id) if d.leaker != null else ""
	for x: Dictionary in d.knows:
		var hot: bool = str(x.id) == by
		var feel := "shell.web.dead" if x.dead else "shell.web.told" if hot else "shell.web.friend" if float(x.feel) > 0.1 else "shell.web.foe" if float(x.feel) < -0.1 else "shell.web.cool"
		who.append({"ref": str(x.id), "who": x, "name": x.name, "about": Kit.t(feel), "hot": hot or float(x.feel) < -0.1 and not x.dead, "band": 0, "to": []})
	p.add(_named(Web.of(title, [{"letter": "", "out": false}], who, []), title))

static func _named(w: Web, title: String) -> Web:
	w.set_meta("called", Kit.t("shell.web") + ": " + title)
	return w
