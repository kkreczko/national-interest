class_name NightBook
extends RefCounted

var g := {}
var error := ""
var frames: Array = []
var places: Array = []
var regions: Array = []
var parties: Array = []
var order: Array = []
var chief := false
var of_region: Array = []
var began := 0

static func read(country: int, ask := {}) -> NightBook:
	var b := NightBook.new()
	var r: Dictionary = await Net.ask("politics.night", ask.merged({"country": country}))
	if r.ok:
		b.take(r.result)
	else:
		b.error = r.error
	return b

func take(x: Dictionary) -> void:
	g = x
	frames = g.frames
	places = g.places
	regions = g.regions
	chief = int(g.seats_total) == 0
	parties = g.parties
	for i in parties.size():
		if parties[i].party == null:
			parties[i].party = {"id": i, "short": "?", "name": "?", "color": "#888888", "views": [0.0, 0.0, 0.0, 0.0], "ref": ""}
	of_region = []
	for r in regions.size():
		of_region.append([])
	for i in places.size():
		of_region[int(places[i].region)].append(i)
	order = range(parties.size()).filter(func(i: int) -> bool: return float(parties[i].votes) > 0.0001)
	order.sort_custom(func(a: int, b: int) -> bool: return float(parties[a].votes) > float(parties[b].votes))
	began = 0
	while began < frames.size() - 1 and frames[began].ahead == null and float(frames[began + 1].counted) <= 0.0:
		began += 1

func last() -> float:
	return float(frames.size() - 1)

func tone(i: int) -> Color:
	return AssemblyPage.tone(parties[i].party)

func short(i: int) -> String:
	return str(parties[i].party.short)

func _pair(t: float) -> Array:
	var a := clampi(int(floorf(t)), 0, frames.size() - 1)
	var b := mini(a + 1, frames.size() - 1)
	return [frames[a], frames[b], clampf(t - a, 0.0, 1.0)]

func hour(t: float) -> float:
	var p := _pair(t)
	return lerpf(p[0].hour, p[1].hour, p[2])

func counted(t: float) -> float:
	var p := _pair(t)
	return lerpf(p[0].counted, p[1].counted, p[2])

func stations(t: float) -> float:
	var p := _pair(t)
	return lerpf(p[0].stations, p[1].stations, p[2])

func done(t: float, i: int) -> float:
	var p := _pair(t)
	return lerpf(p[0].done[i], p[1].done[i], p[2])

func got(x: Dictionary, j: int, f: float) -> float:
	return maxf(float(x.votes[j]) * f - float(x.lean[j]) * f * (1.0 - f) * 0.5, 0.0)

func votes(t: float) -> Array:
	var out: Array = []
	out.resize(parties.size())
	out.fill(0.0)
	var all := 0.0
	for i in places.size():
		var f := done(t, i)
		if f > 0.0:
			for j in out.size():
				var v := got(places[i], j, f)
				out[j] += v
				all += v
	return out.map(func(v: float) -> float: return v / all) if all > 0.0 else out

func region(t: float, r: int) -> Dictionary:
	var votes_here: Array = []
	votes_here.resize(parties.size())
	votes_here.fill(0.0)
	var exit := votes_here.duplicate()
	var came := 0.0
	var all := 0.0
	var asked := 0.0
	for i: int in of_region[r]:
		var x: Dictionary = places[i]
		var f := done(t, i)
		var cast := 0.0
		for j in parties.size():
			cast += float(x.votes[j])
			votes_here[j] += got(x, j, f)
		all += cast
		came += cast * f
		if x.exit != null and hour(t) >= float(x.closes) - 0.001:
			asked += cast
			for j in parties.size():
				exit[j] += float(x.exit[j]) * cast
	return {"counted": came / maxf(all, 1e-9), "all": all, "votes": votes_here.map(func(v: float) -> float: return v / came if came > 0.0 else 0.0), "exit": exit.map(func(v: float) -> float: return v / asked if asked > 0.0 else 0.0), "asked": asked > 0.0}

func ahead(t: float) -> Dictionary:
	var p := _pair(t)
	if p[0].ahead == null:
		return {}
	if p[1].ahead == null or p[2] <= 0.0:
		return p[0].ahead
	var k: float = p[2]
	var mix := func(a: Array, b: Array) -> Array:
		var out: Array = []
		for i in a.size():
			out.append([lerpf(a[i][0], b[i][0], k), lerpf(a[i][1], b[i][1], k), lerpf(a[i][2], b[i][2], k)])
		return out
	var one := func(a: Array, b: Array) -> Array:
		var out: Array = []
		for i in a.size():
			out.append(lerpf(a[i], b[i], k))
		return out
	return {"votes": mix.call(p[0].ahead.votes, p[1].ahead.votes), "seats": mix.call(p[0].ahead.seats, p[1].ahead.seats), "lead": one.call(p[0].ahead.lead, p[1].ahead.lead), "majority": one.call(p[0].ahead.majority, p[1].ahead.majority), "stays": lerpf(p[0].ahead.stays, p[1].ahead.stays, k)}

func known(t: float) -> Array:
	var h := hour(t)
	return g.moments.filter(func(m: Dictionary) -> bool: return float(m.hour) <= h + 0.001)

func place_of(h: float) -> float:
	for i in frames.size() - 1:
		if h <= float(frames[i + 1].hour):
			var room := float(frames[i + 1].hour) - float(frames[i].hour)
			return i + (clampf((h - float(frames[i].hour)) / room, 0.0, 1.0) if room > 0.0 else 1.0)
	return last()

func side(t: float) -> int:
	var v := votes(t)
	var best := -1
	for i in v.size():
		if v[i] > 0.0 and (best < 0 or v[i] > v[best]):
			best = i
	return best

static func words(key: String, args := {}) -> String:
	return Kit.t("ui.night." + key, args)

static func clock(h: float) -> String:
	var all := roundi(h * 60.0)
	return words("clock", {"h": all / 60, "m": "%02d" % (all % 60)})

func claim(m: Dictionary) -> String:
	var who := str(parties[int(m.party)].party.name) if m.party != null else ""
	return words("claim." + str(m.claim), {"party": who, "chamber": g.chamber})
