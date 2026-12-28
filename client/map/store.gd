extends RefCounted

const WORLD := Vector2(8192, 4070)
const LAND := {
	"index_world": [8192, 4070, Image.FORMAT_RG8, false],
	"index_europe": [8192, 6288, Image.FORMAT_RG8, false],
	"field_world": [8192, 4070, Image.FORMAT_RG8, true],
	"field_europe": [8192, 6288, Image.FORMAT_RG8, true],
	"glow_world": [2048, 1018, Image.FORMAT_R8, true],
	"glow_europe": [2048, 1572, Image.FORMAT_R8, true],
	"biome_world": [4096, 2035, Image.FORMAT_RGBA8, true],
	"biome_europe": [4096, 3144, Image.FORMAT_RGBA8, true],
	"height_world": [6144, 3052, Image.FORMAT_RH, true],
	"height_europe": [4096, 3144, Image.FORMAT_RH, true],
	"reach": [2048, 1018, Image.FORMAT_R8, false],
	"noise": [512, 512, Image.FORMAT_RGB8, true],
	"fields": [1024, 1024, Image.FORMAT_RGB8, true],
	"ink": [2048, 2048, Image.FORMAT_RGB8, true],
	"glyphs": [2048, 924, Image.FORMAT_R8, true],
}
const HEAVY := ["index_world", "index_europe", "field_world", "field_europe", "biome_europe"]
const BLOBS := ["pick_world", "pick_europe", "props", "symbols", "ribbon_vertex", "ribbon_custom", "ribbon_index", "tracks"]
const TABLES := ["atlas", "names", "glyphs", "props", "ribbons", "net"]

var atlas := {}
var tables := {}
var blobs := {}
var images := {}
var textures := {}
var rect := Rect2()
var regions: Array = []
var countries: Array = []
var owner_of := PackedInt32Array()
var home_of := PackedInt32Array()
var count_of := PackedInt32Array()
var first_of := PackedInt32Array()
var places := {}
var labels := {}
var atlas_of := PackedInt32Array()
var _heights := {}
var _picks := {}
var _jobs: Array = []
var _half := false
var _lock := Mutex.new()

func begin(half: bool) -> int:
	_half = half
	_jobs = []
	for n: String in LAND:
		_jobs.append(["image", n])
	for n: String in BLOBS:
		_jobs.append(["blob", n])
	for n: String in TABLES:
		_jobs.append(["table", n])
	if Look.land.has("inks"):
		tables.inks = JSON.parse_string(FileAccess.get_file_as_string("res://map/data/inks.json"))
	return WorkerThreadPool.add_group_task(_job, _jobs.size(), 4, true)

func begin_heavy(half: bool) -> int:
	_half = half
	_jobs = []
	for n: String in HEAVY:
		_jobs.append(["image", n])
	return WorkerThreadPool.add_group_task(_job, _jobs.size(), 3, true)

func _job(i: int) -> void:
	var kind: String = _jobs[i][0]
	var name: String = _jobs[i][1]
	var value: Variant
	match kind:
		"image":
			value = _image(name)
		"blob":
			value = _raw(name)
		"table":
			value = JSON.parse_string(FileAccess.get_file_as_string(_glyphs(".json") if name == "glyphs" else Updater.map_data + name + ".json"))
	_lock.lock()
	match kind:
		"image":
			images[name] = value
		"blob":
			blobs[name] = value
		"table":
			tables[name] = value
	_lock.unlock()

func _raw(name: String) -> PackedByteArray:
	return FileAccess.get_file_as_bytes(Updater.map_data + name + ".bin").decompress_dynamic(-1, FileAccess.COMPRESSION_DEFLATE)

func _image(name: String) -> Image:
	var spec: Array = LAND[name]
	if name == "glyphs" and Look.plain:
		spec = [2048, Look.land.glyph_rows, Image.FORMAT_R8, true]
	var bytes := FileAccess.get_file_as_bytes(_glyphs(".bin") if name == "glyphs" else Updater.map_data + name + ".bin").decompress(_bytes(spec), FileAccess.COMPRESSION_DEFLATE)
	var im := Image.create_from_data(spec[0], spec[1], false, spec[2], bytes)
	if name.begins_with("height"):
		_lock.lock()
		_heights[name] = bytes
		_lock.unlock()
	if _half and name in HEAVY:
		if name.begins_with("index"):
			im.resize(spec[0] / 2, spec[1] / 2, Image.INTERPOLATE_NEAREST)
		else:
			im.shrink_x2()
	if spec[3]:
		im.generate_mipmaps()
	return im

func _glyphs(kind: String) -> String:
	return "res://map/data/" + Look.land.glyphs + kind if Look.plain else Updater.map_data + "glyphs" + kind

func _bytes(spec: Array) -> int:
	var per: int = {Image.FORMAT_RG8: 2, Image.FORMAT_R8: 1, Image.FORMAT_RGBA8: 4, Image.FORMAT_RGB8: 3, Image.FORMAT_RH: 2}[spec[2]]
	return int(spec[0]) * int(spec[1]) * per

func upload(name: String) -> void:
	textures[name] = ImageTexture.create_from_image(images[name])
	images.erase(name)

func settle() -> void:
	atlas = tables.atlas
	var e: Array = atlas.europe
	rect = Rect2(e[0], e[1], e[2] - e[0], e[3] - e[1])
	regions = atlas.regions
	countries = atlas.countries
	var by := {}
	count_of.resize(countries.size())
	for i in countries.size():
		by[countries[i][0]] = i
		atlas_of.append(i)
	for r: Array in regions:
		owner_of.append(by[r[1]])
		count_of[by[r[1]]] += 1
	home_of = owner_of.duplicate()
	first_of = owner_of.duplicate()
	for part: Array in [["pick_world", 4070], ["pick_europe", 6288]]:
		var all: PackedInt32Array = (blobs[part[0]] as PackedByteArray).to_int32_array()
		var rows: int = part[1]
		var n := (all.size() - rows - 1) / 2
		_picks[part[0]] = [all.slice(0, rows + 1), all.slice(rows + 1, rows + 1 + n), all.slice(rows + 1 + n)]
		blobs.erase(part[0])

func pick(p: Vector2) -> int:
	if p.y < 0.0 or p.y >= WORLD.y:
		return -1
	var x := fposmod(p.x, WORLD.x)
	var name := "pick_world"
	var cx := int(x)
	var cy := int(p.y)
	if rect.grow(-22.0).has_point(Vector2(x, p.y)):
		name = "pick_europe"
		cx = int((x - rect.position.x) / rect.size.x * 8192.0)
		cy = int((p.y - rect.position.y) / rect.size.y * 6288.0)
	var t: Array = _picks[name]
	var lo: int = t[0][cy]
	var hi: int = t[0][cy + 1]
	var starts: PackedInt32Array = t[1]
	while hi - lo > 1:
		var mid := (lo + hi) / 2
		if starts[mid] <= cx:
			lo = mid
		else:
			hi = mid
	return int(t[2][lo]) - 1

func km(p: Vector2) -> float:
	var x := fposmod(p.x, WORLD.x)
	var y := clampf(p.y, 0.0, WORLD.y - 1.0)
	if rect.grow(-22.0).has_point(Vector2(x, y)):
		return _sample("height_europe", (x - rect.position.x) / rect.size.x * 4096.0, (y - rect.position.y) / rect.size.y * 3144.0, 4096, 3144)
	return _sample("height_world", x / WORLD.x * 6144.0, y / WORLD.y * 3052.0, 6144, 3052)

func _sample(name: String, x: float, y: float, w: int, h: int) -> float:
	var b: PackedByteArray = _heights[name]
	x -= 0.5
	y -= 0.5
	var ix := clampi(int(x), 0, w - 2)
	var iy := clampi(int(y), 0, h - 2)
	var fx := clampf(x - ix, 0.0, 1.0)
	var fy := clampf(y - iy, 0.0, 1.0)
	var at := (iy * w + ix) * 2
	var a := lerpf(b.decode_half(at), b.decode_half(at + 2), fx)
	at += w * 2
	return lerpf(a, lerpf(b.decode_half(at), b.decode_half(at + 2), fx), fy)

func relief(p: Vector2, rise: float) -> float:
	var h := maxf(km(p), 0.0)
	return h * 1.75 / (1.0 + h * 0.07) * rise

func region_name(i: int) -> String:
	return regions[i][2 if I18n.lang == "pl" else 3]

func country_name(i: int) -> String:
	return countries[i][1 if I18n.lang == "pl" else 2]

func fill(c: int) -> Color:
	var own := Color(countries[c][3] as String)
	if not Look.land.has("inks"):
		return own
	var played: bool = Game.mode() == "play" and Game.country() >= 0
	var inks: Array = Look.land.mine if played and Game.country() == c else Look.land.inks
	var code: String = countries[c][0]
	var seen: Dictionary = tables.inks.sight.get(countries[Game.country()][0], {}) if played else {}
	if tables.inks.states.has(code):
		return Color(inks[int(seen.get(code, tables.inks.states[code]))])
	return Color(inks[c % inks.size()])

func town(i: int) -> Vector2:
	return Vector2(regions[i][6], regions[i][7])

func place(c: int) -> Variant:
	if places.has(c):
		return places[c]
	return tables.names.countries[atlas_of[c]].get(I18n.lang) if atlas_of[c] >= 0 and count_of[c] > 0 else null

func country_label(c: int) -> Array:
	if labels.has(c):
		return labels[c]
	return atlas.country_labels[atlas_of[c]] if atlas_of[c] >= 0 else [4096.0, 1800.0, 200.0, 400.0]

func capital(c: int) -> int:
	return int(countries[c][4])

func reassign(list: Array, owners: Array) -> bool:
	if owners.size() != regions.size():
		return false
	var next := PackedInt32Array()
	for o: Variant in owners:
		next.append(int(o))
	if next == owner_of and list.size() == countries.size():
		return false
	var by := {}
	for i in atlas.countries.size():
		by[atlas.countries[i][0]] = i
	var first := PackedInt32Array()
	first.resize(regions.size())
	first.fill(-1)
	countries = []
	atlas_of = PackedInt32Array()
	var renamed: Array = []
	for i in list.size():
		var d: Dictionary = list[i]
		var k: int = by.get(d.iso3, -1)
		atlas_of.append(k)
		var c: Array = atlas.countries[k].duplicate() if k >= 0 else [d.iso3, d.name.pl, d.name.en, d.color, maxi(next.find(i), 0)]
		if k >= 0 and (c[1] != d.name.pl or c[2] != d.name.en):
			c[1] = d.name.pl
			c[2] = d.name.en
			renamed.append(i)
		countries.append(c)
		for r in regions.size() if k >= 0 else 0:
			if regions[r][1] == d.iso3:
				first[r] = i
	first_of = first
	owner_of = next
	home_of = next.duplicate()
	count_of = PackedInt32Array()
	count_of.resize(countries.size())
	places = {}
	labels = {}
	var touched := {}
	for c: int in renamed:
		touched[c] = true
	for i in owner_of.size():
		count_of[owner_of[i]] += 1
		if owner_of[i] != first_of[i]:
			touched[owner_of[i]] = true
			if first_of[i] >= 0:
				touched[first_of[i]] = true
	for c: int in touched:
		if count_of[c] > 0:
			_fit(c)
			if owner_of[int(countries[c][4])] != c:
				countries[c][4] = owner_of.find(c)
	return true

func _fit(c: int) -> void:
	var spots: Array = []
	var low := Vector2.INF
	var high := -Vector2.INF
	for i in owner_of.size():
		if owner_of[i] == c:
			var l: Array = atlas.region_labels[i]
			var x: float = l[0]
			if not spots.is_empty():
				x = spots[0].x + wrapf(x - spots[0].x, -WORLD.x * 0.5, WORLD.x * 0.5)
			var at := Vector2(x, l[1])
			spots.append(at)
			low = low.min(at - Vector2.ONE * l[2])
			high = high.max(at + Vector2.ONE * l[2])
	var wide := maxf(high.x - low.x, high.y - low.y)
	var middle := (low + high) * 0.5
	labels[c] = [fposmod(middle.x, WORLD.x), middle.y, wide * 0.4, maxf(wide, 24.0)]
	var tries := spots.duplicate()
	tries.append(middle)
	for i in spots.size():
		tries.append((spots[i] + spots[(i + 1) % spots.size()]) * 0.5)
	var step := clampf(wide / 90.0, 0.25, 12.0)
	var best: Array = []
	var score := 0.0
	for at: Vector2 in tries.slice(0, 160):
		if not _within(at, c):
			continue
		for k in 9:
			var a := (k - 4) * 0.16
			var way := Vector2(cos(a), sin(a))
			var ends := [0.0, 0.0]
			for side in 2:
				var sign := 1.0 if side == 0 else -1.0
				while ends[side] < wide * 1.5 and _within(at + way * sign * (ends[side] + step), c):
					ends[side] += step
			var length: float = ends[0] + ends[1]
			var on: Vector2 = at + way * (ends[0] - ends[1]) * 0.5
			var tall := 0.0
			while tall < length * 0.3 and _within(on + way.orthogonal() * (tall + step), c) and _within(on - way.orthogonal() * (tall + step), c):
				tall += step
			var worth := length * (1.0 - absf(a) * 0.35) * sqrt(maxf(tall, step))
			if worth > score:
				score = worth
				best = [on, a, length, tall]
	if best.is_empty():
		best = [spots[0], 0.0, wide * 0.7, wide * 0.15]
	var name := country_name(c).to_upper()
	var length := maxf(best[2] * 0.86, 6.0)
	var size := minf(length / maxf(name.length() * 0.78, 1.0), maxf(best[3] * 1.5, 1.6))
	places[c] = [fposmod(best[0].x, WORLD.x), best[0].y, best[1], 0.0, size, minf(length, size * name.length() * 1.25)]

func _within(p: Vector2, c: int) -> bool:
	var r := pick(p)
	return r >= 0 and owner_of[r] == c

func aura(name: String) -> Image:
	var im := _image(name)
	im.clear_mipmaps()
	var europe := name.ends_with("europe")
	var frame := rect if europe else Rect2(Vector2.ZERO, WORLD)
	var size := im.get_size()
	var unit := frame.size.x / size.x
	var box := _reach("pick_europe" if europe else "pick_world", frame)
	if box.has_area():
		_patch(im, Rect2i((box.grow(70.0).position - frame.position) / unit, box.grow(70.0).size / unit).intersection(Rect2i(Vector2i.ZERO, size)), frame.position, unit)
	im.generate_mipmaps()
	return im

func _reach(name: String, frame: Rect2) -> Rect2:
	var t: Array = _picks[name]
	var rows: PackedInt32Array = t[0]
	var starts: PackedInt32Array = t[1]
	var ids: PackedInt32Array = t[2]
	var scale := frame.size.x / 8192.0
	var x0 := 1 << 30
	var x1 := -1
	var y0 := -1
	var y1 := -1
	for y in rows.size() - 1:
		for k in range(rows[y], rows[y + 1]):
			var r := ids[k] - 1
			if r >= 0 and owner_of[r] != first_of[r]:
				x0 = mini(x0, starts[k])
				x1 = maxi(x1, starts[k + 1] if k + 1 < rows[y + 1] else 8191)
				y0 = y if y0 < 0 else y0
				y1 = y
	return Rect2(frame.position + Vector2(x0, y0) * scale, Vector2(x1 - x0, y1 - y0 + 1) * scale) if x1 >= 0 else Rect2()

func _patch(im: Image, box: Rect2i, origin: Vector2, unit: float) -> void:
	var w := box.size.x
	var h := box.size.y
	if w < 3 or h < 3:
		return
	var home := PackedInt32Array()
	home.resize(w * h)
	var far := PackedFloat32Array()
	far.resize(w * h)
	far.fill(1.0e6)
	for y in h:
		for x in w:
			var r := pick(origin + (Vector2(box.position + Vector2i(x, y)) + Vector2(0.5, 0.5)) * unit)
			home[y * w + x] = owner_of[r] if r >= 0 else -1
	for y in h:
		for x in w:
			var i := y * w + x
			if x == 0 or y == 0 or x == w - 1 or y == h - 1:
				var g := minf(im.get_pixel(box.position.x + x, box.position.y + y).r, 0.996)
				far[i] = g * 10.0 / (1.0 - g) / unit
				continue
			if home[i] < 0:
				continue
			for j: int in [i + 1, i + w]:
				if home[j] >= 0 and home[j] != home[i]:
					far[i] = 0.5
					far[j] = 0.5
	for y in range(1, h):
		for x in range(1, w - 1):
			var i := y * w + x
			far[i] = minf(far[i], minf(minf(far[i - 1], far[i - w]) + 1.0, minf(far[i - w - 1], far[i - w + 1]) + 1.414))
	for y in range(h - 2, -1, -1):
		for x in range(w - 2, 0, -1):
			var i := y * w + x
			far[i] = minf(far[i], minf(minf(far[i + 1], far[i + w]) + 1.0, minf(far[i + w - 1], far[i + w + 1]) + 1.414))
	for y in range(1, h - 1):
		for x in range(1, w - 1):
			var n := far[y * w + x] * unit
			im.set_pixel(box.position.x + x, box.position.y + y, Color(n / (n + 10.0), 0, 0))
