extends RefCounted

signal updated

const WIDTH := 1024
const REBELS := "5d3b73"
const SPEC := {
	"population": ["cool", "log", "number", 0.0],
	"gdp": ["cool", "log", "dollar", 0.0],
	"approval": ["split", "plain", "percent", 0.5],
	"mood": ["split", "plain", "percent", 0.5],
	"radicalism": ["hot", "zero", "percent", 0.0],
	"unrest": ["hot", "zero", "percent", 0.0],
	"damage": ["hot", "zero", "percent", 0.0],
	"faith_practice": ["cool", "plain", "percent", 0.0],
	"faith_tension": ["hot", "zero", "percent", 0.0],
	"epidemic": ["hot", "zero", "percent", 0.0],
	"flight": ["hot", "zero", "percent", 0.0],
	"refugees": ["hot", "zero", "percent", 0.0],
	"made": ["cool", "root", "usd", 0.0],
	"flow_good": ["cool", "root", "usd", 0.0],
	"flow_trade": ["cool", "zero", "percent", 0.0],
	"flow_people": ["cool", "zero", "percent", 0.0],
	"flow_refugees": ["cool", "zero", "percent", 0.0],
	"borders": ["hot", "zero", "percent", 0.0],
	"transport": ["cool", "plain", "index", 0.0],
	"power": ["cool", "plain", "index", 0.0],
	"digital": ["cool", "plain", "index", 0.0],
	"housing": ["cool", "plain", "index", 0.0],
	"unemployment": ["hot", "plain", "percent", 0.0],
	"growth": ["split", "centre", "percent", 0.0],
	"inflation": ["hot", "plain", "percent", 0.0],
	"stability": ["cool", "plain", "percent", 0.0],
	"shadow": ["hot", "zero", "percent", 0.0],
	"press_freedom": ["split", "plain", "percent", 0.5],
	"relations": ["split", "centre", "number", 0.0],
	"price": ["split_back", "ratio", "ratio", 0.0],
	"stock": ["cool", "log", "number", 0.0],
	"climate_temp": ["warm", "plain", "celsius", 0.0],
	"climate_temp_anomaly": ["split_back", "centre", "celsius", 0.0],
	"climate_rain": ["cool", "plain", "rain", 0.0],
	"climate_rain_anomaly": ["split", "ratio", "ratio", 0.0],
	"climate_soil": ["cool", "plain", "percent", 0.0],
	"climate_drought": ["hot", "zero", "percent", 0.0],
	"climate_crops": ["split", "ratio", "ratio", 0.0],
	"climate_river": ["split", "ratio", "ratio", 0.0],
	"climate_hazard": ["hot", "zero", "percent", 0.0],
	"climate_warning": ["hot", "zero", "percent", 0.0],
}

var material: ShaderMaterial
var spotlight := -1
var fixed := {}
var values := PackedFloat32Array()
var holder := PackedInt32Array()
var damage := PackedFloat32Array()
var unrest := PackedFloat32Array()
var layer := "political"
var _store: RefCounted
var _shade: RefCounted
var flows := {}
var _legend := {}
var _image: Image
var _texture: ImageTexture
var _old: ImageTexture
var _swap := 1.0
var _serial := 0
var _side := {}
var _marked := {}
var _rebels := {}

func setup(store: RefCounted, shade: RefCounted, ground: ShaderMaterial) -> void:
	_store = store
	_shade = shade
	material = ground
	holder = store.owner_of.duplicate()
	damage.resize(holder.size())
	unrest.resize(holder.size())
	_image = Image.create_empty(WIDTH, 3, false, Image.FORMAT_RGBAF)
	_paint()
	_old = ImageTexture.create_from_image(_image)
	_texture = ImageTexture.create_from_image(_image)
	if _shade != null:
		_shade.put("regions", _texture)
	else:
		material.set_shader_parameter("regions", _texture)
	material.set_shader_parameter("regions_old", _old)

func legend() -> Dictionary:
	return _legend

func refresh() -> void:
	_serial += 1
	var serial := _serial
	layer = fixed.get("layer", Game.layer)
	var good: Variant = fixed.get("args", Game.layer_args).get("good")
	if not Game.has_game():
		holder = _store.owner_of.duplicate()
		damage.fill(0.0)
		unrest.fill(0.0)
		values = _local(layer)
		_apply()
		return
	var params := {"layer": layer}
	if good != null:
		params.good = good
	var weather := layer.begins_with("climate_")
	var fight := layer == "war"
	var tied := layer.begins_with("flow_")
	var goods := layer in ["made", "flow_good"]
	var r: Dictionary = await Net.ask("economy.good_map", {"country": _whose()}.merged({"good": good} if layer == "flow_good" and good != null else {})) if goods else await Net.ask("world.map", {"layer": "damage"} if weather or fight or tied else params)
	var streams := {}
	if goods and r.ok:
		streams = r.result if r.result.has("list") else {}
	elif tied and r.ok:
		var f: Dictionary = await Net.ask("world.flows", {"kind": layer.trim_prefix("flow_"), "country": _whose()})
		streams = f.result if f.ok else {}
		r.result.values = _shares(streams, r.result.owner)
	if fight and r.ok:
		r.result.values = await _camps()
	if weather and r.ok:
		var key := layer.trim_prefix("climate_")
		var k: Dictionary = await Net.ask("climate.map", {"layer": key})
		if k.ok:
			r.result.values = k.result.layers[key]
	var d: Dictionary = await Net.ask("world.map", {"layer": "damage"})
	var u: Dictionary = await Net.ask("world.map", {"layer": "unrest"})
	if serial != _serial:
		return
	flows = streams
	if r.ok:
		values = PackedFloat32Array(r.result.values)
		holder = PackedInt32Array(r.result.owner)
	if d.ok:
		damage = PackedFloat32Array(d.result.values)
	if u.ok:
		unrest = PackedFloat32Array(u.result.values)
	_apply()

func mark(hit: Array, goal: Array) -> void:
	var now := {}
	for i in hit:
		now[int(i)] = Look.RED
	for i in goal:
		now[int(i)] = Look.BRASS
	if now == _marked:
		return
	_marked = now
	_apply()
	_swap = 0.99

func _whose() -> int:
	if Game.mode() == "play" or not Game.selection.begins_with("country:"):
		return maxi(Game.country(), 0)
	return int(Game.selection.get_slice(":", 1))

func _shares(f: Dictionary, owners: Array) -> Array:
	var part := {}
	for x: Dictionary in f.get("list", []):
		part[int(x.country)] = (float(x.out) + float(x.in)) / maxf(float(f.out) + float(f.in), 1e-9)
	return owners.map(func(c: Variant) -> float: return part.get(int(c), 0.0))

func _camps() -> Array:
	var side := {}
	var rebels := {}
	var fights: Dictionary = await Net.ask("conflict.world")
	if fights.ok:
		for m: Dictionary in fights.result.movements:
			if m.phase in ["insurgency", "war", "frozen"]:
				for b: Dictionary in m.regions:
					rebels[int(b.region)] = maxf(rebels.get(int(b.region), 0.0), 0.22 + 0.78 * float(b.hold))
	_rebels = rebels
	var r: Dictionary = await Net.ask("nations.wars")
	var mine := Game.country() if Game.mode() == "play" else -1
	if r.ok:
		for w: Dictionary in r.result:
			if w.get("until") != null:
				continue
			var ours: bool = mine >= 0 and w.defenders.any(func(c: Variant) -> bool: return int(c) == mine)
			var part: bool = ours or mine >= 0 and w.attackers.any(func(c: Variant) -> bool: return int(c) == mine)
			for k: Array in [[w.attackers, -1.0 if ours or not part else 1.0], [w.defenders, 1.0 if ours or not part else -1.0]]:
				for c: Variant in k[0]:
					if part or not side.has(int(c)):
						side[int(c)] = k[1] * (1.0 if part or mine < 0 else 0.4)
	_side = side
	return Array(_store.owner_of).map(func(c: int) -> float: return side.get(c, 0.0))

func feed(name: String, v: PackedFloat32Array, owners: PackedInt32Array, harm: PackedFloat32Array, anger: PackedFloat32Array) -> void:
	_serial += 1
	layer = name
	values = v
	holder = owners
	damage = harm
	unrest = anger
	_apply()

func _local(name: String) -> PackedFloat32Array:
	var out := PackedFloat32Array()
	if name == "population":
		for r: Array in _store.regions:
			out.append(float(r[8]) / maxf(r[9], 1.0))
	return out

func _apply() -> void:
	_old.update(_image)
	_paint()
	_texture.update(_image)
	_swap = 0.0
	updated.emit()

func step(dt: float) -> void:
	if _swap < 1.0:
		_swap = minf(_swap + dt * 3.2, 1.0)
		material.set_shader_parameter("swap", _swap)

func _paint() -> void:
	var fills := _colours()
	for i in holder.size():
		if _marked.has(i):
			fills[i] = (_marked[i] as Color).srgb_to_linear()
		elif not _marked.is_empty():
			fills[i] = fills[i].lerp(Look.PAPER.srgb_to_linear(), 0.7)
		var home: int = _store.owner_of[i]
		var own := (_store.fill(home) as Color).srgb_to_linear()
		var by := (_store.fill(holder[i]) as Color).srgb_to_linear()
		if holder[i] != home and absf(own.get_luminance() - by.get_luminance()) < 0.08:
			by = by.darkened(0.45)
		if layer == "war" and _side.get(holder[i], 0.0) != 0.0:
			by = (Look.BLUE if _side[holder[i]] > 0.0 else Look.RED).srgb_to_linear()
		_image.set_pixel(i, 0, fills[i])
		_image.set_pixel(i, 1, Color(by, 1.0 if holder[i] != home else 0.0))
		_image.set_pixel(i, 2, Color(home, holder[i], damage[i], unrest[i]))

func _colours() -> PackedColorArray:
	var out := PackedColorArray()
	_legend = {}
	if layer == "political" or values.size() < holder.size():
		for i in holder.size():
			var c: Color = _store.fill(_store.owner_of[i])
			out.append(c.srgb_to_linear())
		return out
	if layer == "war":
		var ramp := Look.colours(Looks.RAMPS.war)
		for i in holder.size():
			out.append(blend(ramp, values[i] * 0.5 + 0.5).lerp(Color(REBELS), 0.85 * _rebels.get(i, 0.0)).srgb_to_linear())
		var own := Game.mode() == "play"
		_legend = {"colors": Array(ramp), "low": I18n.t("ui.war.foes" if own else "ui.war.attackers"), "high": I18n.t("ui.war.ours" if own else "ui.war.defenders"), "marks": [[Color(REBELS), I18n.t("rebels.legend")]]}
		return out
	var spec: Array = SPEC.get(layer, ["cool", "plain", "number", 0.0])
	var ramp := ramp_of(spec[0])
	var log_scale: bool = spec[1] in ["log", "ratio"]
	var sorted := PackedFloat32Array()
	var root: bool = spec[1] == "root"
	for v in values:
		if is_finite(v):
			sorted.append(log(maxf(v, 1e-6)) if log_scale else sqrt(maxf(v, 0.0)) if root else v)
	sorted.sort()
	var lo := sorted[int(sorted.size() * 0.03)]
	var hi := sorted[int(sorted.size() * 0.97)]
	match spec[1]:
		"zero":
			lo = 0.0
			hi = maxf(sorted[sorted.size() - 1], 0.12)
		"root":
			lo = 0.0
			hi = maxf(sorted[int(sorted.size() * 0.995)], 1e-4)
		"centre", "ratio":
			hi = maxf(maxf(absf(lo), absf(hi)), 0.02)
			if layer.begins_with("climate_") and log_scale:
				hi = minf(hi, log(3.0))
			lo = -hi
	if hi - lo < 1e-4:
		hi = lo + 1e-4
	for v in values:
		var t := ((log(maxf(v, 1e-6)) if log_scale else sqrt(maxf(v, 0.0)) if root else v) - lo) / (hi - lo)
		out.append(blend(ramp, t).srgb_to_linear())
	_legend = {"colors": Array(ramp), "low": _format(spec[2], exp(lo) if log_scale else lo), "high": _format(spec[2], exp(hi) if log_scale else hi * hi if root else hi)}
	if layer.begins_with("flow_") and not flows.is_empty():
		var names := {"name": Game.country_name(int(flows.country))}
		_legend.marks = [[Look.fill(Look.RED), I18n.t(layer.replace("flow_", "map.flow.") + ".out", names)], [Look.GREEN if layer == "flow_good" else Look.BLUE, I18n.t(layer.replace("flow_", "map.flow.") + ".in", names)]]
	if layer == "flow_good" and not flows.get("edges", []).is_empty():
		_legend.marks.append([Book.ink("economy"), I18n.t("map.flow.good.others")])
	return out

func _format(kind: String, v: float) -> String:
	match kind:
		"percent":
			return I18n.percent(v, 0 if absf(v) >= 0.1 else 1)
		"usd":
			return I18n.money(v, "USD")
		"dollar":
			return I18n.t("map.dollars", {"n": I18n.num(v)})
		"index":
			return I18n.num(v * 100.0)
		"celsius":
			return I18n.num(v, 1) + " °C"
		"rain":
			return I18n.num(v) + " mm"
		"ratio":
			return "×" + I18n.num(v, 2)
	return I18n.num(v, 0 if absf(v) >= 10.0 else 1)

static func ramp_of(name: String) -> PackedColorArray:
	var out := Look.colours(Looks.RAMPS[name.trim_suffix("_back")])
	if name == "split_back":
		out.reverse()
	return out

static func blend(ramp: PackedColorArray, t: float) -> Color:
	var x := clampf(t, 0.0, 1.0) * (ramp.size() - 1)
	var i := mini(int(x), ramp.size() - 2)
	return ramp[i].lerp(ramp[i + 1], x - i)
