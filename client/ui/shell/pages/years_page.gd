class_name YearsPage
extends RefCounted

const QUARTER := 3
const LEAST := 8
const LAGS := 5
const NAMED := 3
static var _first := "inflation"
static var _second := "unemployment"
static var _lag := 0

static func fill(p: PanelBase) -> void:
	for k: String in ["first", "second"]:
		if p.args.get(k) is String:
			if k == "first":
				_first = p.args.first
			else:
				_second = p.args.second
		p.args.erase(k)
	var kept := await OfficePage._kept(p)
	var live: Array = kept.values().filter(func(f: Dictionary) -> bool: return int(f.known) > QUARTER and f.moves)
	if live.size() < 2:
		p.add(Poster.note(Kit.t("ui.first_quarter.note")))
		return
	var ids := live.map(func(f: Dictionary) -> String: return f.id)
	_first = _first if _first in ids else ids[0]
	_second = _second if _second in ids and _second != _first else ids.filter(func(k: String) -> bool: return k != _first)[0]
	var names := OfficePage._named(live)
	p.add(Kit.flow([_pick(p, "shell.years.first", names, _first, true), _pick(p, "shell.years.second", names, _second, false)], 10))
	var got := await OfficePage._series(p, [_first, _second])
	if got.is_empty():
		return
	var a := OfficePage._told(kept[_first], got)
	var b := OfficePage._told(kept[_second], got)
	var steps := _steps(a, b)
	p.section(Kit.t("shell.years"))
	p.add(Poster.note(Kit.t("shell.years.about")))
	if steps.size() < LEAST:
		p.add(Cards.skip(Kit.para(Kit.t("shell.years.few", {"n": LEAST * QUARTER / 12}), 15)))
		return
	var title := [Poster.capital(str(kept[_first].name)), Poster.capital(str(kept[_second].name))]
	_plot(p, steps, a, b, title)
	_lags(p, steps, title)

static func _pick(p: PanelBase, key: String, names: Array, now: String, first: bool) -> Control:
	var o := OfficePage._choice(p, names, now, func(k: String) -> void:
		var was := _first if first else _second
		if first:
			_first = k
			_second = was if _second == k else _second
		else:
			_second = k
			_first = was if _first == k else _first)
	return Cards.skip(Kit.row([Kit.text(Kit.t(key), 14, Look.TEXT_DIM), o], 8))

static func _steps(a: Dictionary, b: Dictionary) -> Array:
	var from := maxi(a.start, b.start)
	var to := mini(a.start + a.values.size(), b.start + b.values.size()) - 1
	var out: Array = []
	var m := to
	while m - QUARTER >= from:
		var v := [a.values[m - a.start], a.values[m - QUARTER - a.start], b.values[m - b.start], b.values[m - QUARTER - b.start]]
		if null in v:
			break
		out.push_front({"date": m, "a": float(v[0]) - float(v[1]), "b": float(v[2]) - float(v[3])})
		m -= QUARTER
	return out

static func _pairs(steps: Array, lag: int) -> Array:
	var x := PackedFloat64Array()
	var y := PackedFloat64Array()
	for i in range(lag, steps.size()):
		x.append(steps[i - lag].a)
		y.append(steps[i].b)
	return [x, y]

static func _signed(say: Callable) -> Callable:
	return func(v: float) -> String: return ("+" if v > 0.0 else "") + str(say.call(v))

static func _plot(p: PanelBase, steps: Array, a: Dictionary, b: Dictionary, title: Array) -> void:
	_lag = _lag if steps.size() - _lag >= LEAST else 0
	var xy := _pairs(steps, _lag)
	var n: int = xy[0].size()
	var share := Tie.share(xy[0], xy[1])
	var by_chance := Tie.chance(n)
	var up := share >= 0.5
	var seen := absf(share - 0.5) > by_chance
	p.add(Cards.skip(Poster.lead(Kit.t("shell.ties.of", {"n": roundi((share if up else 1.0 - share) * 100.0)}), Kit.t("shell.years.together" if up else "shell.years.apart"))))
	p.add(Cards.skip(Kit.para(Kit.t("shell.ties.seen" if seen else "shell.ties.unseen", {"low": maxi(roundi((0.5 - by_chance) * 100.0), 0), "high": mini(roundi((0.5 + by_chance) * 100.0), 100)}), 15, Look.TEXT if seen else Look.TEXT_DIM)))
	var dots: Array = []
	for i in n:
		var back := n - 1 - i
		dots.append({"id": -1, "name": I18n.date(int(steps[i + _lag].date)), "x": xy[0][i], "y": xy[1][i], "rank": 0 if back == 0 else 1 if back < 4 else 2, "named": back < NAMED, "weight": float(-back)})
	var chart := Scatter.of(dots, [Kit.t("shell.years.change", {"a": title[0]}), Kit.t("shell.years.change", {"a": title[1]})], [_signed(a.say), _signed(b.say)], Tie.fit(xy[0], xy[1]))
	chart.set_meta("called", Kit.t("shell.ties.pair", {"a": title[0], "b": title[1]}))
	p.add(Cards.skip(chart))
	p.add(Poster.note(Kit.t("shell.years.reading", {"n": n})))
	p.add(Cards.skip(Kit.para(Kit.t("shell.ties.cause"), 15)))

static func _lags(p: PanelBase, steps: Array, title: Array) -> void:
	p.section(Kit.t("shell.years.lags"))
	p.add(Poster.note(Kit.t("shell.years.lags_about", {"a": title[0], "b": title[1]})))
	for lag in LAGS:
		if steps.size() - lag < LEAST:
			break
		var xy := _pairs(steps, lag)
		var share := Tie.share(xy[0], xy[1])
		var seen := absf(share - 0.5) > Tie.chance(xy[0].size())
		var name := Kit.text(Kit.t("shell.years.lag.%d" % lag), 15, Look.TEXT, Look.ui_bold if lag == _lag else Look.ui)
		var word := Kit.text(Kit.t("shell.years.beyond_chance" if seen else "shell.years.chance"), 13, Look.TEXT if seen else Look.TEXT_DIM)
		var show := Kit.button(Kit.t("shell.ties.show"), func() -> void:
			_lag = lag
			p.reload())
		show.disabled = lag == _lag
		p.add(Cards.skip(Kit.row([Kit.wide(name), Kit.fixed(word, 150), Kit.fixed(Pull.of(share - 0.5, 0.5, 0, NAN, Look.TEXT if seen else Look.TEXT_DIM), 150), Kit.fixed(Kit.number(Kit.t("shell.ties.of", {"n": roundi(maxf(share, 1.0 - share) * 100.0)}), Look.TEXT, 14), 84), show], 12)))
