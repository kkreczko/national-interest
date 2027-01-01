class_name WarningsPage
extends RefCounted

const BAR := 190.0

static func fill(p: PanelBase) -> void:
	var d: Variant = await p.get_data("nations.warnings")
	if d == null:
		return
	p.add(Poster.note(Kit.t("shell.warn.about")))
	for home: bool in [true, false]:
		var list: Array = d.list.filter(func(x: Dictionary) -> bool: return bool(x.home) == home)
		p.section(Kit.t("shell.warn.home" if home else "shell.warn.abroad"))
		if list.is_empty():
			p.add(Poster.note(Kit.t("shell.warn.none")))
		for x: Dictionary in list:
			p.add(_one(x, d.bands))

static func _one(x: Dictionary, bands: Array) -> Control:
	var id := "warn.%d.%s" % [int(x.about), str(x.kind)]
	var tone := Look.RED if int(x.band) > 1 else Look.TEXT
	var c := Kit.col(6)
	var head: Array = [Kit.wide(Cards.skip(Kit.para(Poster.capital(str(x.text)), 18, tone, Look.ui_bold)))]
	if int(x.band) > 0:
		head.append(Cards.skip(Kit.text(Kit.t("shell.warn.since", {"date": I18n.date(int(x.since))}), 14, Look.TEXT_DIM)))
	c.add_child(Kit.row(head, 12))
	c.add_child(_bar(id + ".level", "level", float(x.level), Look.fill(Look.RED) if int(x.band) > 1 else Book.ink("world"), bands))
	c.add_child(_bar(id + ".sure", "sure", float(x.sure), Look.TEXT))
	if x.stale:
		c.add_child(Poster.note(Kit.t("shell.warn.stale", {"date": I18n.date(int(x.fresh))})))
	c.add_child(Kit.line())
	return c

static func _bar(id: String, key: String, v: float, color: Color, marks: Array = []) -> Control:
	var name := Kit.t("shell.warn." + key)
	return IntelPage._told(Poster.line(name, ScaleBar.of([[v, color]], 1.0, marks, 12.0), I18n.percent(v, 0)), id, name, Kit.t("shell.warn.%s.about" % key), v)

static func reins(p: PanelBase, d: Dictionary) -> void:
	p.section(Kit.t("shell.reins"))
	for k: String in ["asked", "courts"]:
		p.add(IntelPage._share("reins." + k, Kit.t("shell.reins." + k), Kit.t("shell.reins.%s.about" % k), float(d[k]), Book.ink("world")))
	var who: Control = Cards.skip(Kit.text(Kit.t("shell.reins.nobody"), 15, Look.TEXT_DIM))
	if d.member != null:
		who = Kit.entity(d.member.id, str(d.member.name) + (" (%s)" % str(d.member.party) if d.member.party != null else ""), 15)
	var line := Poster.line(Kit.t("shell.reins.member"), who)
	line.get_child(0).custom_minimum_size.x = IntelPage.LABEL
	p.add(line)
	p.add(Poster.note(Kit.t("shell.reins.outside", {"n": int(d.months), "all": int(d.outside), "out": int(d.out)})))

static func stations(p: PanelBase, list: Array) -> void:
	p.section(Kit.t("shell.stations"))
	p.add(Poster.note(Kit.t("shell.stations.about")))
	for x: Dictionary in list.slice(0, 12):
		var name := Kit.t("shell.stations.share")
		var id := "station.%d" % int(x.country)
		var bar: Control = IntelPage._told(IntelPage._bar(float(x.share), Book.ink("world"), BAR), id, name, Kit.t("shell.stations.share.about"), float(x.share))
		var state := Kit.t("shell.stations.months", {"n": int(x.months)}) if int(x.months) > 0 else Kit.t("shell.stations.full")
		if not x.embassy:
			state = Kit.t("shell.stations.closed")
		p.add(Kit.row([Kit.wide(ForeignPage._who(int(x.country))), bar, Kit.fixed(Cards.skip(Kit.text(state, 14, Look.RED if not x.embassy else Look.TEXT_DIM)), 170)], 12))
