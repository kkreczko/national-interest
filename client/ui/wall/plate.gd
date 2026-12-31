class_name Plate
extends ColorRect

const Layers := preload("res://map/layers.gd")
const Store := preload("res://map/store.gd")
const SHADER := preload("res://ui/wall/plate.gdshader")
const PARTS := ["index_world", "index_europe", "field_world", "field_europe"]
const NORTH := 330.0
const SOUTH := 3420.0
const LEAST := 150.0
const DETAIL := 900.0
signal told
var layers := Layers.new()
var look := "near"
var store: RefCounted
var frame := Rect2()
var whose := -1

static func source(n: Node) -> Node:
	for m: Node in n.get_tree().get_nodes_in_group("map"):
		if m.get("ready_now") and m.get("store") != null:
			return m
	return null

static func of(from: RefCounted, name: String, args: Dictionary, view: String) -> Plate:
	var p := Plate.new()
	var s := p.dress(from, view)
	p.layers.fixed = {"layer": name, "args": args}
	p.layers.setup(from, null, s)
	p.layers.updated.connect(p._tell)
	p.resized.connect(p._fit)
	p.clip_contents = true
	return p

func dress(from: RefCounted, view: String) -> ShaderMaterial:
	store = from
	look = view
	var s := ShaderMaterial.new()
	s.shader = SHADER
	material = s
	for k: String in PARTS:
		s.set_shader_parameter(k, from.textures[k])
	var r: Rect2 = from.rect
	s.set_shader_parameter("rect", Vector4(r.position.x, r.position.y, r.end.x, r.end.y))
	s.set_shader_parameter("sea", Look.SEA)
	s.set_shader_parameter("land", Color(Looks.LAND.land))
	s.set_shader_parameter("ink", Look.TEXT)
	return s

func _tell() -> void:
	told.emit()

func _fit() -> void:
	if size.x < 2.0 or size.y < 2.0:
		return
	var r := _region()
	var shape := size.x / size.y
	if look == "world":
		r = Rect2(0, NORTH, Store.WORLD.x, SOUTH - NORTH)
		if r.size.x / r.size.y > shape:
			var cut := r.size.y * shape
			r = Rect2(clampf(_region().get_center().x - cut * 0.5, 0.0, r.size.x - cut), r.position.y, cut, r.size.y)
		else:
			var tall := r.size.x / shape
			r = Rect2(r.position.x, r.position.y + (r.size.y - tall) * 0.4, r.size.x, tall)
	elif r.size.x / r.size.y < shape:
		var more := r.size.y * shape
		r = Rect2(r.get_center().x - more * 0.5, r.position.y, more, r.size.y)
	else:
		var more := r.size.x / shape
		r = Rect2(r.position.x, r.get_center().y - more * 0.5, r.size.x, more)
	frame = r
	(material as ShaderMaterial).set_shader_parameter("frame", Vector4(r.position.x, r.position.y, r.size.x, r.size.y))
	(material as ShaderMaterial).set_shader_parameter("within", 1.0 if r.size.x < DETAIL else 0.0)
	queue_redraw()

func _region() -> Rect2:
	var out := Rect2()
	var mine := whose if whose >= 0 else maxi(Game.me(), 0)
	var home: Vector2 = store.town(store.capital(mine))
	for i: int in store.regions.size():
		if store.owner_of[i] == mine:
			var at: Vector2 = store.town(i)
			if at.distance_to(home) < 700.0:
				out = Rect2(at, Vector2.ZERO) if not out.has_area() and out.position == Vector2.ZERO else out.expand(at)
	out = out.grow(maxf(out.size.length() * 0.13, 12.0))
	return out if look == "state" else out.grow(maxf(maxf(out.size.x, out.size.y) * 0.7, LEAST))

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		var i: int = store.pick(frame.position + e.position / size * frame.size)
		if i >= 0:
			Cards.attach(self, "region:%d" % i if look == "state" else "country:%d" % int(layers.holder[i]))
		else:
			remove_meta("card")
