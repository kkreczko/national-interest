class_name RecordView
extends RefCounted

const LARGE := ["time", "turns", "ruled", "opposition", "words"]
const ACROSS := 16
const GAMES := 12
const NAME := 250.0
const SIGNS := {
	"own_words": "speech", "bills": "paper", "bills_passed": "book", "bills_rejected": "close", "bills_amended": "tools", "bills_vetoed": "hand", "vetoes_overridden": "seat", "laws_struck": "scales", "decrees": "stamp", "decrees_struck": "scales",
	"cabinets_formed": "state", "cabinets_fallen": "state", "partners_joined": "hand", "partners_left": "chain", "elections_won": "ballot", "elections_lost": "ballot", "appointed": "official", "dismissed": "official", "resigned": "official", "decided": "case",
	"talks": "speech", "bribes_offered": "coin", "bribes_taken": "coin", "bribes_refused": "coin", "bribes_reported": "scales", "operations": "eye", "operations_done": "eye", "operations_failed": "eye", "operations_exposed": "eye",
	"treaties_signed": "paper", "treaties_broken": "paper", "treaties_betrayed": "paper", "treaties_expired": "paper", "ultimatums_sent": "envelope", "ultimatums_obeyed": "envelope", "bluffs_called": "envelope", "ultimatums_received": "envelope", "ultimatums_yielded": "envelope",
	"wars_begun": "shield", "wars_suffered": "shield", "wars_joined": "shield", "wars_won": "shield", "wars_lost": "shield", "wars_settled": "shield", "dead_ours": "grave", "dead_theirs": "grave", "dead_civilians": "grave",
	"crises": "siren", "disasters": "storm", "coups": "soldier", "revolutions": "people", "interventions": "tools", "experiments": "tube",
	"lessons": "student", "scenarios": "globe", "codes": "envelope", "files": "paper", "led": "seat", "watched": "eye", "edited": "tools", "states": "globe",
}
const HARM := ["bills_rejected", "bills_vetoed", "laws_struck", "decrees_struck", "cabinets_fallen", "partners_left", "elections_lost", "operations_failed", "operations_exposed", "treaties_broken", "treaties_betrayed", "bluffs_called", "wars_lost", "dead_ours", "dead_civilians", "coups", "revolutions", "crises", "disasters"]
const INKS := {"law": "state", "cabinet": "state", "people": "society", "world": "world", "war": "force", "trouble": "force", "tools": "record", "games": "record"}

static func value(unit: String, v: float) -> String:
	match unit:
		"hours": return Kit.t("record.hours", {"n": I18n.num(v, 0 if v >= 10.0 else 1)}) if v >= 1.0 else Kit.t("record.minutes", {"n": I18n.num(floorf(v * 60.0))})
		"months": return Kit.t("cards.months", {"n": I18n.num(v)}) if v < 24.0 else Kit.t("record.years", {"n": I18n.num(v / 12.0, 1)})
		"percent": return I18n.percent(v, 1)
		"dollars": return I18n.num(v) + " USD"
	return I18n.num(v)

static func day(at: Variant) -> String:
	if at == null or int(at) <= 0:
		return ""
	var d := Time.get_date_dict_from_unix_time(int(at) + int(Time.get_time_zone_from_system().bias) * 60)
	return Kit.t("record.day", {"d": "%02d" % d.day, "m": "%02d" % d.month, "y": d.year})

static func fill(add: Callable, section: Callable, d: Dictionary) -> void:
	var all: bool = d.has("games")
	var rows := {}
	for s in d.sections:
		for r in s.rows:
			rows[r.id] = r
	_lead(add, d, rows, all)
	if all:
		_games(add, section, d)
	else:
		_line(add, d.series, "")
	_records(add, section, d, all)
	for s in d.sections:
		if s.id != "time":
			_section(add, section, s, all)
	_firsts(add, section, d, all)

static func _tip(c: Control, r: Dictionary, all: bool) -> Control:
	if not all:
		return Cards.attach(c, "tally." + str(r.id))
	c.tooltip_text = str(r.about)
	if c.mouse_filter == Control.MOUSE_FILTER_IGNORE:
		c.mouse_filter = Control.MOUSE_FILTER_PASS
	for x in c.find_children("*", "Control", true, false):
		if x.mouse_filter == Control.MOUSE_FILTER_STOP:
			x.mouse_filter = Control.MOUSE_FILTER_PASS
	return Cards.skip(c)

static func _fact(r: Dictionary, all: bool) -> Control:
	var words := value(str(r.unit), float(r.value))
	return _tip(Poster.fact(words, str(r.name)) if Look.look == "d" else Kit.stat(str(r.name), words), r, all)

static func _lead(add: Callable, d: Dictionary, rows: Dictionary, all: bool) -> void:
	if all and d.aside != null:
		add.call(Kit.para(Kit.t("record.aside", {"file": str(d.aside)}), 15, Look.AMBER))
	if all and d.games.is_empty():
		add.call(Kit.para(Kit.t("record.none"), 16))
	elif all:
		add.call(Kit.dim(Kit.t("record.about"), 14))
	else:
		add.call(Cards.skip(Kit.dim(Kit.t("record.late" if d.late else "record.own", {"date": I18n.date(int(d.since))}), 14)))
	var big: Dictionary = rows.time if all or d.country == null else rows.ruled
	if Look.look == "d":
		add.call(_tip(Poster.lead(value(str(big.unit), float(big.value)), str(big.name)), big, all))
	var list: Array = []
	for k: String in (["turns", "led", "states", "watched", "edited", "ruled", "words"] if all else ["time", "turns", "opposition", "words"]):
		if k in ["watched", "edited", "opposition"] and float(rows[k].value) <= 0.0:
			continue
		list.append(_fact(rows[k], all))
	if Look.look != "d":
		list.push_front(_fact(big, all))
	add.call(Poster.facts(list, 4) if Look.look == "d" else Kit.flow(list, 26))

static func _section(add: Callable, section: Callable, s: Dictionary, all: bool) -> void:
	var seen: Array = s.rows.filter(func(r: Dictionary) -> bool: return float(r.value) > 0.0 and not r.id in LARGE)
	var rest: Array = s.rows.filter(func(r: Dictionary) -> bool: return float(r.value) <= 0.0 and not r.id in LARGE)
	if s.id == "games":
		return
	section.call(str(s.name))
	for r in seen:
		add.call(_row(r, str(s.id), all))
	if not rest.is_empty():
		add.call(Cards.skip(Kit.dim(Kit.t("record.never", {"list": ", ".join(rest.map(func(r: Dictionary) -> String: return str(r.name).left(1).to_lower() + str(r.name).substr(1)))}), 13)))

static func _row(r: Dictionary, section: String, all: bool) -> Control:
	var v := float(r.value)
	var hand := float(r.get("by_hand", v))
	var split := r.has("by_ministers") and float(r.by_ministers) > 0.0
	var said := Kit.t("record.split", {"hand": I18n.num(hand), "ministers": I18n.num(float(r.by_ministers))}) if split else ""
	if Look.look != "d":
		var c := Kit.row([Kit.wide(Kit.para(str(r.name), 15))])
		if split:
			c.add_child(Cards.skip(Kit.text(said, 13, Look.TEXT_DIM)))
		c.add_child(Kit.fixed(Kit.number(I18n.num(v)), 90))
		return _tip(c, r, all)
	var ink := Look.fill(Look.RED) if r.id in HARM else Book.ink(str(INKS.get(section, "record")))
	var sign: String = SIGNS.get(r.id, "paper")
	var one := maxf(Poster.unit(v, ACROSS), 1.0)
	var middle := Kit.col(2)
	middle.add_child(Count.of([[sign, ink, hand / one], [sign, Look.TEXT_DIM, (v - hand) / one]], 24.0))
	if split:
		middle.add_child(Cards.skip(Kit.text(said, 13, Look.TEXT_DIM)))
	if one > 1.0:
		middle.add_child(Cards.skip(Kit.text(Kit.t("record.unit", {"n": I18n.num(one)}), 13, Look.TEXT_DIM)))
	var line := Poster.line(str(r.name), middle, I18n.num(v))
	line.get_child(0).custom_minimum_size.x = NAME
	return _tip(line, r, all)

static func _records(add: Callable, section: Callable, d: Dictionary, all: bool) -> void:
	if d.records.is_empty():
		return
	section.call(Kit.t("record.records"))
	for r in d.records:
		var words := I18n.date(int(r.date))
		if all:
			words = _name(_find(d.games, str(r.game))) + ", " + words
		var c := Kit.row([Kit.wide(Kit.para(str(r.name), 15)), Kit.fixed(Cards.skip(Kit.text(words, 14, Look.TEXT_DIM)), 230), Kit.fixed(Kit.number(value(str(r.unit), float(r.value)), Look.TEXT, 18), 120)], 14)
		add.call(_tip(c, r, all))

static func _firsts(add: Callable, section: Callable, d: Dictionary, all: bool) -> void:
	if d.firsts.is_empty():
		return
	section.call(Kit.t("record.firsts"))
	var list: Array = d.firsts.duplicate()
	if not all:
		list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return int(a.date) < int(b.date))
	for r in list:
		var words := I18n.date(int(r.date))
		if all:
			words = _name(_find(d.games, str(r.game))) + ", " + words
		add.call(Cards.skip(Kit.row([Kit.wide(Kit.para(str(r.name), 15)), Kit.fixed(Kit.text(words, 14, Look.TEXT_DIM), 230), Kit.fixed(Kit.text(day(r.at), 14, Look.TEXT_DIM), 120)], 14)))

static func _find(games: Array, id: String) -> Dictionary:
	var i := games.find_custom(func(g: Dictionary) -> bool: return g.id == id)
	return games[i] if i >= 0 else {}

static func _name(g: Dictionary) -> String:
	return I18n.pick(g.words) if not g.get("words", {}).is_empty() else str(g.get("name", ""))

static func _games(add: Callable, section: Callable, d: Dictionary) -> void:
	if d.games.is_empty():
		return
	section.call(Kit.t("record.games"))
	for g in d.games.slice(0, GAMES):
		var c := Kit.col(4)
		var mode := "" if g.mode == "play" else Kit.t("mode." + str(g.mode)) + " · "
		var played := value("hours", float(g.time))
		var words := Kit.t("record.game", {"mode": mode, "from": I18n.date(int(g.since)), "to": I18n.date(int(g.date)), "time": played, "turns": I18n.num(float(g.turns)), "day": day(g.at)})
		c.add_child(Kit.row([Kit.wide(Kit.text(_name(g), 18, Look.TEXT, Look.hero if Look.look == "d" else Look.caps_bold))]))
		c.add_child(Kit.dim(words, 13))
		_line(func(x: Control) -> void: c.add_child(x), g.series, "approval")
		add.call(Kit.card(c))
	if d.games.size() > GAMES:
		add.call(Kit.dim(Kit.t("record.more", {"n": d.games.size() - GAMES}), 13))

static func _line(add: Callable, s: Variant, only: String) -> void:
	if not s is Dictionary or int(s.get("version", 0)) != 1:
		return
	for k: String in ["approval", "growth"]:
		var got: Array = s.lines.get(k, [])
		if got.size() < 3 or only != "" and k != only:
			continue
		var full: Array = []
		for v in got:
			for i in int(s.step):
				full.append(v)
		var words := Kit.text(Kit.t("record.line." + k), 13, Look.TEXT_DIM)
		add.call(words if only != "" else Cards.attach(words, k))
		if Look.look == "d":
			var lines := Lines.of([{"values": full, "tone": Book.ink("record"), "main": true, "mute": true}], int(s.start), func(v: float) -> String: return I18n.percent(v, 1), k == "growth", 110.0 if only != "" else 150.0)
			add.call(lines if only != "" else Cards.attach(lines, k))
			continue
		var chart := LineChart.new()
		chart.custom_minimum_size.y = 96 if only != "" else 150
		chart.show_series({Kit.t("metric." + k): full}, int(s.start), true, k == "growth")
		add.call(chart if only != "" else Cards.attach(chart, k))
