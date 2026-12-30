class_name Reign
extends VBoxContainer

const FIGURES := ["growth", "inflation", "unemployment"]
const PLAIN := 0
static var _done := {}
static var _going := ""
var marks: Array = []
var _own := {}
var _world := {}
var _start := 0
var _charts := VBoxContainer.new()
var _foot := VBoxContainer.new()

func get_data(method: String, params := {}) -> Variant:
	if method == "world.history":
		params = params.merged({"country": Game.me()})
	var r: Dictionary = await Net.ask(method, params)
	return r.result if r.ok and is_inside_tree() else null

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	Net.pushed.connect(_pushed)
	var own: Variant = await get_data("world.history", {"metrics": ["approval"] + FIGURES})
	var got := await Published.read(self, Published.states(), FIGURES)
	if own == null or got.is_empty() or own.series.approval.size() < 2:
		return
	_own = own.series
	_start = int(own.start)
	for k: String in FIGURES:
		_world[k] = _middle(got.series.values().map(func(s: Dictionary) -> Array: return Published.values(s, k)), _own[k].size())
	add_child(_charts)
	add_child(_foot)
	_show()
	_offer()

func _exit_tree() -> void:
	Net.pushed.disconnect(_pushed)

static func _middle(list: Array, long: int) -> Array:
	var all := list.filter(func(v: Array) -> bool: return v.size() == long)
	return range(long).map(func(i: int) -> float:
		var c := PackedFloat64Array(all.map(func(v: Array) -> float: return v[i]))
		c.sort()
		return c[c.size() / 2])

func _name() -> String:
	return str(Game.status.meta.born)

func _show() -> void:
	Kit.clear(_charts)
	var alone: Dictionary = {}
	if _done.has(_name()):
		var r: Variant = await get_data("lab.report", {"name": _done[_name()]})
		alone = {} if r == null else r
	Kit.clear(_charts)
	_charts.add_child(Kit.para(Kit.t("finale.charts.about" if alone.is_empty() else "finale.charts.alone_about", {"us": Game.country_name(Game.me())}), 15, Look.TEXT_DIM))
	for k: String in ["approval"] + FIGURES:
		_charts.add_child(_chart(k, alone))
	for c: Node in _charts.get_children():
		Cards.skip(c)

func _chart(k: String, alone: Dictionary) -> Control:
	var c := Kit.col(2)
	var say := func(v: float) -> String: return I18n.percent(v, 0 if k == "approval" else 1)
	var now := float(_own[k].back())
	c.add_child(Kit.row([Kit.wide(Kit.text(Poster.capital(Kit.t("metric." + k)), 16, Look.TEXT, Look.ui_bold)), Kit.number(say.call(now), Look.TEXT, 18)], 14))
	var lines: Array = []
	var words := ""
	var measure := {}
	if not alone.is_empty():
		var iso: String = Game.defs.countries[Game.me()].iso3
		var line: Array = alone.curves[iso][k][PLAIN].mean
		lines.append({"values": line, "tone": Look.TEXT, "name": Kit.t("finale.alone.name"), "mute": true})
		var gap := _gap(k, line)
		var by: Dictionary = alone.table[iso][k][PLAIN].effect.average
		words = Kit.t("finale.alone.small" if absf(gap) <= _limit(by) else "finale.alone.gap", {"n": Kit.signed(gap * 100.0, false)})
		measure = _measure(k, gap, by, int(alone.plan.runs))
	elif k != "approval":
		lines.append({"values": _world[k], "tone": Look.TEXT_DIM, "name": Kit.t("finale.middle"), "mute": true})
		words = Kit.t("finale.middle.now", {"n": say.call(_world[k].back())})
	if words != "":
		var said := Kit.para(words, 14, Look.TEXT_DIM)
		c.add_child(said if measure.is_empty() else Cards.tell(said, "own.finale." + k, measure))
	lines.append({"values": _own[k], "tone": Look.fill(Look.RED), "main": true, "name": Game.country_name(Game.me()), "mute": true})
	c.add_child(Lines.of(lines, _start, say, false, 130.0, marks))
	return c

func _gap(k: String, line: Array) -> float:
	var long := mini(line.size(), _own[k].size())
	var gap := 0.0
	for i in range(1, long):
		gap += (float(_own[k][i]) - float(line[i])) / (long - 1)
	return gap

static func _limit(by: Dictionary) -> float:
	return maxf(float(by.noise), float(by.chance))

static func _measure(k: String, gap: float, by: Dictionary, runs: int) -> Dictionary:
	var say := func(v: float) -> String: return Kit.t("shell.trial.points", {"n": I18n.num(v * 100.0, 2)})
	var facts: Array = [[Kit.t("finale.measure.runs"), str(runs)], [Kit.t("finale.measure.gap"), say.call(absf(gap))], [Kit.t("finale.measure.spread"), say.call(float(by.chance))], [Kit.t("finale.measure.noise"), say.call(float(by.noise))]]
	return {"name": Poster.capital(Kit.t("metric." + k)) + ": " + Kit.t("finale.measure"), "about": Kit.t("finale.measure.about"), "facts": facts.map(func(f: Array) -> Dictionary: return {"name": f[0], "text": f[1]})}

func _offer() -> void:
	Kit.clear(_foot)
	if _done.has(_name()):
		return
	var b := Kit.button(Kit.t("finale.alone"), func() -> void:
		var r: Dictionary = await Net.ask("office.alone")
		if r.ok:
			_going = str(r.result.name)
			_tell(Kit.t("shell.trial.running", {"percent": I18n.percent(0.0, 0)}))
		else:
			_tell(I18n.error(str(r.error))))
	_foot.add_child(Kit.para(Kit.t("finale.alone.about"), 15))
	_foot.add_child(Kit.flow([Cards.skip(b)]))

func _tell(words: String) -> void:
	Kit.clear(_foot)
	_foot.add_child(Cards.skip(Kit.para(words, 15)))

func _pushed(kind: String, data: Variant) -> void:
	if kind != "lab" or not data is Dictionary or _going == "":
		return
	if data.has("result") and str(data.result).begins_with(_going) and not data.get("cancelled", false):
		_going = ""
		_done[_name()] = str(data.result)
		Kit.clear(_foot)
		await _show()
	elif data.has("error"):
		_going = ""
		_tell(I18n.error(str(data.error)))
	elif data.get("running", false):
		_tell(Kit.t("shell.trial.running", {"percent": I18n.percent(float(data.done) / maxf(float(data.total), 1.0), 0)}))
	else:
		_going = ""
		_offer()
