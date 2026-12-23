extends RefCounted

const DIR := "res://map/data/"
const WORLD := Vector2(8192, 4070)
const LAND := {
	"index_world": [8192, 4070, Image.FORMAT_RG8, false],
	"index_europe": [8192, 6288, Image.FORMAT_RG8, false],
	"field_world": [8192, 4070, Image.FORMAT_RG8, true],
	"field_europe": [8192, 6288, Image.FORMAT_RG8, true],
	"glow_world": [4096, 2035, Image.FORMAT_R8, true],
	"glow_europe": [4096, 3144, Image.FORMAT_R8, true],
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
			value = JSON.parse_string(FileAccess.get_file_as_string(DIR + name + ".json"))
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
	return FileAccess.get_file_as_bytes(DIR + name + ".bin").decompress_dynamic(-1, FileAccess.COMPRESSION_DEFLATE)

func _image(name: String) -> Image:
	var spec: Array = LAND[name]
	var bytes := FileAccess.get_file_as_bytes(DIR + name + ".bin").decompress(_bytes(spec), FileAccess.COMPRESSION_DEFLATE)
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
	for r: Array in regions:
		owner_of.append(by[r[1]])
		count_of[by[r[1]]] += 1
	home_of = owner_of.duplicate()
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

func town(i: int) -> Vector2:
	return Vector2(regions[i][6], regions[i][7])
