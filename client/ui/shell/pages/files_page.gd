class_name FilesPage
extends RefCounted

const GROUPS := ["cabinet", "coalition", "opposition", "home", "abroad"]
const FIRST := 8
const ORDER := ["files_proof", "files_kept", "files_months", "files_scandal"]

static var _wide: Dictionary = {}

static func fill(p: PanelBase) -> void:
	if p.args.get("about") != null:
		await _one(p, str(p.args.about))
		return
	var list: Variant = await p.get_data("people.files")
	if list == null:
		return
	p.add(Poster.note(Kit.t("files.about")))
	if list.is_empty():
		p.add(Poster.note(Kit.t("files.none")))
		return
	var heavy: Array = list.filter(func(f: Dictionary) -> bool: return float(f.strength) > 0.0)
	var light: Array = list.filter(func(f: Dictionary) -> bool: return float(f.strength) <= 0.0)
	if heavy.is_empty():
		p.add(Poster.note(Kit.t("files.none.heavy")))
	else:
		p.add(Poster.note(Kit.t("files.group.about")))
		for g: String in GROUPS:
			var part: Array = heavy.filter(func(f: Dictionary) -> bool: return f.group == g)
			if part.is_empty():
				continue
			p.section("%s (%d)" % [Kit.t("files.group." + g), part.size()])
			p.add(Ledger.of([{"name": Kit.t("files.who"), "wide": 176.0}, {"name": Kit.t("files.what")}, {"name": Kit.t("files.weight"), "wide": 92.0}, {"name": Kit.t("files.strength"), "wide": 92.0}], (part if _wide.has(g) else part.slice(0, FIRST)).map(_entry), 2))
			if part.size() > FIRST:
				p.add(Poster.actions([Cards.skip(Kit.button(Kit.t("files.fewer") if _wide.has(g) else Kit.t("files.all", {"n": part.size()}), _turn.bind(p, g)))]))
	if light.is_empty():
		return
	p.section(Kit.t("files.light"))
	p.add(Poster.note(Kit.t("files.light.about", {"n": light.size()})))
	p.add(Kit.flow(light.map(func(f: Dictionary) -> Control: return Cards.skip(Kit.link(str(f.name), _open.bind(str(f.id)), 15))), 16))

static func _turn(p: PanelBase, g: String) -> void:
	if not _wide.erase(g):
		_wide[g] = true
	p.reload()

static func _entry(f: Dictionary) -> Dictionary:
	var who := Kit.col(-1)
	who.add_child(Cards.skip(Kit.link(str(f.name), _open.bind(str(f.id)), 16)))
	who.add_child(Cards.skip(Kit.para(Poster.capital(str(f.person.position)) if f.person != null else Kit.t("files.state"), 13, Look.TEXT_DIM)))
	var clean: bool = float(f.breach) <= 0.0
	var bits := [Kit.t("files.clean" if clean else "files.dirty"), I18n.date(int(f.moved))]
	if f.leaves.size() > 1:
		bits.push_front(Kit.t("files.more", {"n": f.leaves.size() - 1}))
	var what := Kit.col(-1)
	what.add_child(Cards.skip(Kit.para(Poster.capital(_deed(f.leaves[0])), 15)))
	what.add_child(Cards.skip(Kit.para(" · ".join(bits), 13, Look.TEXT_DIM if clean else Look.RED)))
	return {"cells": [who, what, _bar(str(f.id).replace(":", "."), "weight", float(f.gravest), Look.fill(Look.RED)), _bar(str(f.id).replace(":", "."), "strength", float(f.strength), Look.fill(Look.RED))], "by": [str(f.name), _deed(f.leaves[0]), float(f.gravest), float(f.strength)]}

static func _open(id: String) -> void:
	Game.open_panel.emit("intel", {"tab": "files", "about": id})

static func _bar(id: String, key: String, v: float, color: Color) -> Control:
	return IntelPage._told(Poster.hold(ScaleBar.of([[v, color]], 1.0, [], 12.0), 80.0), "file.%s.%s" % [id, key], Kit.t("files." + key), Kit.t("files.%s.about" % key), v)

static func _deed(l: Dictionary) -> String:
	return str(l.deed) if l.deed != null else str(l.text)

static func _one(p: PanelBase, about: String) -> void:
	var list: Variant = await p.get_data("people.files", {"about": about})
	if list == null:
		return
	p.add(Poster.actions([Cards.skip(Kit.button(Kit.t("files.back"), func() -> void: Game.open_panel.emit("intel", {"tab": "files"})))]))
	if list.is_empty():
		p.add(Poster.note(Kit.t("files.empty")))
		return
	var f: Dictionary = list[0]
	var id := about.replace(":", ".")
	if f.person != null:
		p.add(Panels.person_row(f.person))
	else:
		p.add(Kit.entity(about, str(f.name), 20))
	p.add(Poster.note(Kit.t("files.since", {"since": I18n.date(int(f.since)), "moved": I18n.date(int(f.moved))})))
	p.add(IntelPage._share("file.%s.strength" % id, Kit.t("files.strength"), Kit.t("files.strength.about"), float(f.strength), Look.fill(Look.RED)))
	p.add(IntelPage._share("file.%s.breach" % id, Kit.t("files.breach"), Kit.t("files.breach.about"), float(f.breach), Look.TEXT))
	p.section(Kit.t("files.holds"))
	for i in f.leaves.size():
		p.add(_leaf(f.leaves[i], "%s.%d" % [id, i]))
	if not f.given.is_empty():
		p.section(Kit.t("files.given"))
		for g: Dictionary in f.given:
			p.add(_given(g))
	p.section(Kit.t("files.knows"))
	p.add(Poster.note(Kit.t("files.knows.about" if not f.knows.is_empty() else "files.knows.nobody")))
	for x: Dictionary in f.knows:
		p.add(Panels.person_row(x))
	p.section(Kit.t("files.use"))
	if float(f.strength) <= 0.0:
		_trail(p, f, about)
		return
	p.add(Poster.note(Kit.t("files.use.about")))
	var shut: Array = []
	for w: Dictionary in f.get("ways", []):
		if w.has("error"):
			shut.append(w)
		else:
			p.add(_way(p, w, about))
	for w: Dictionary in shut:
		p.add(Poster.line(Kit.t("files.to." + str(w.way)), Cards.skip(Kit.para(Poster.capital(I18n.error(str(w.error))), 14, Look.TEXT_DIM))))

static func _trail(p: PanelBase, f: Dictionary, about: String) -> void:
	p.add(Poster.note(Kit.t("files.trail")))
	var who := {about: str(f.name)}
	for l: Dictionary in f.leaves:
		for x: Dictionary in l.names:
			who[str(x.id)] = str(x.name)
	for id: String in who:
		if not id.begins_with("person:"):
			continue
		var acts: Array = []
		for a: String in ["surveil", "gather"]:
			acts.append(Panels.act("people." + a, {"person": id}))
		p.add(p.pick(Kit.entity(id, who[id], 16), id, who[id], acts if Game.can_act() else []))

static func _leaf(l: Dictionary, id: String) -> Control:
	var c := Kit.col(5)
	c.add_child(Cards.skip(Kit.para(Poster.capital(str(l.text)) + (" (%d)" % int(l.year) if l.year != null else ""), 17, Look.TEXT, Look.ui_bold)))
	if l.more != null:
		c.add_child(Cards.skip(Kit.para(str(l.more), 15)))
	if l.deed != null:
		c.add_child(Cards.skip(Kit.para(Kit.t("files.counts", {"deed": str(l.deed)}), 14, Look.TEXT_DIM)))
	if not l.names.is_empty():
		c.add_child(Kit.flow([Cards.skip(Kit.text(Kit.t("files.names"), 14, Look.TEXT_DIM))] + l.names.map(func(x: Dictionary) -> Control: return Kit.entity(str(x.id), str(x.name), 15)), 8))
	c.add_child(IntelPage._share("leaf.%s.sure" % id, Kit.t("files.sure"), Kit.t("files.sure.about"), float(l.sure), Look.TEXT))
	if float(l.weight) > 0.0:
		c.add_child(IntelPage._share("leaf.%s.weight" % id, Kit.t("files.weight"), Kit.t("files.weight.about"), float(l.weight), Look.fill(Look.RED)))
	c.add_child(Cards.skip(Kit.para(Kit.t("files.got", {"how": str(l.how), "date": I18n.date(int(l.date))}), 14, Look.TEXT_DIM)))
	var marks: Array = []
	if l.public:
		marks.append("files.public")
	if l.forged:
		marks.append("files.forged")
	if float(l.breach) > 0.0:
		marks.append("files.stands" if l.stands else "files.falls")
	elif l.private:
		marks.append("files.private")
	for k: String in marks:
		c.add_child(Cards.skip(Kit.para(Kit.t(k), 14, Look.RED if k in ["files.falls", "files.forged"] else Look.TEXT_DIM)))
	c.add_child(Kit.line())
	return c

static func _given(g: Dictionary) -> Control:
	var words := Kit.col(-1)
	words.add_child(Kit.row([Cards.skip(Kit.text(Poster.capital(str(g.way_name)), 15)), Kit.wide(Kit.entity(str(g.to), str(g.to_name), 15))], 10))
	if g.out:
		words.add_child(Cards.skip(Kit.para(Kit.t("files.out"), 14, Look.RED)))
	return Kit.row([Kit.wide(words), Cards.skip(Kit.text(I18n.date(int(g.date)), 14, Look.TEXT_DIM))], 12)

static func _way(p: PanelBase, w: Dictionary, about: String) -> Control:
	var way := str(w.way)
	var v: Dictionary = w.preview
	var c := Kit.col(3)
	c.add_child(Cards.skip(Kit.para(Kit.t("files.to." + way), 17, Look.TEXT, Look.ui_bold)))
	c.add_child(Cards.skip(Kit.para(Kit.t("files.to.%s.about" % way), 14, Look.TEXT_DIM)))
	if w.to != null:
		c.add_child(Kit.row([Cards.skip(Kit.text(Kit.t("files.gets"), 14, Look.TEXT_DIM)), Kit.wide(Kit.entity(str(w.to), str(w.to_name), 15))], 8))
	var facts: Array = []
	if v.success != null:
		facts.append(Kit.t("ui.success") + " " + I18n.percent(v.success, 0))
	for k: String in ORDER.filter(func(x: String) -> bool: return v.effects.has(x)) + v.effects.keys().filter(func(x: String) -> bool: return x not in ORDER):
		facts.append(ActionForm.effect_name(k) + " " + Outcome.say(k, float(v.effects[k])))
	if not facts.is_empty():
		c.add_child(Cards.skip(Kit.para(" · ".join(facts), 15)))
	for x: String in v.warnings:
		c.add_child(Cards.skip(Kit.para(I18n.t(x), 14, Look.RED)))
	var acts: Array = [Panels.act("people.give_file", w.params, Kit.t("files.give"))]
	if w.talk != null:
		acts.append({"id": "", "title": Kit.t("files.talk"), "text": "", "run": func() -> void: Game.open_panel.emit("talk", {"person": str(w.talk), "lay": "file:" + about})})
	return p.pick(Kit.card(c), "way:" + way, Kit.t("files.to." + way), acts if Game.can_act() else [])
