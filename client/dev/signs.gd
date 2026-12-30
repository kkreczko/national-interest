extends Control

const HOMES := ["POL", "SAU", "NGA", "IND", "CHN", "IDN", "BRA"]
const PANELS := ["17130F", "231D18", "F1E7D3"]
const PARTIES := ["0a0a50", "111111", "7b0000", "202020", "1b4f9c", "c0392b", "00843d", "ffd400", "fdf38e", "ffffff"]
const BONE := Color("F1E7D3")

func _ready() -> void:
	var out := OS.get_environment("NI_SHOTS")
	if OS.has_environment("NI_SIZE"):
		var wh := OS.get_environment("NI_SIZE").split("x")
		get_window().mode = Window.MODE_WINDOWED
		get_window().size = Vector2i(int(wh[0]), int(wh[1]))
		get_window().content_scale_mode = Window.CONTENT_SCALE_MODE_DISABLED
	Game.defs = {"countries": HOMES.map(func(h: String) -> Dictionary: return {"iso3": h, "color": "888888", "continent": "Europe"})}
	var wrong := _files() + _posts() + _looks()
	print("signs checked, wrong: ", wrong)
	if out == "":
		get_tree().quit(1 if wrong else 0)
		return
	_board()
	await get_tree().create_timer(1.5).timeout
	await RenderingServer.frame_post_draw
	DirAccess.make_dir_recursive_absolute(out)
	get_viewport().get_texture().get_image().save_png(out.path_join("signs.png"))
	get_tree().quit(1 if wrong else 0)

func _names(dir: String) -> Array:
	var names := Array(ResourceLoader.list_directory(dir)).filter(func(f: String) -> bool: return f.ends_with(".webp"))
	names.sort()
	return names

func _files() -> int:
	var wrong := 0
	var people := _names(Portrait.DIR)
	for dir: String in [Portrait.DIR, FaceSign.DIR, Portrait.CAST, Portrait.CAST + "signs/"]:
		var names := _names(dir)
		print(dir, " ", names.size())
		if names != people or names.is_empty():
			wrong += 1
	for name: String in _names(Portrait.CAST + "signs/"):
		var sign: Texture2D = load(Portrait.CAST + "signs/" + name)
		if sign == null or sign.get_size() != load(FaceSign.DIR + name).get_size():
			wrong += 1
	return wrong

func _posts() -> int:
	var wrong := 0
	for office: String in FaceSign.BADGES:
		if not ResourceLoader.exists(FaceSign.DIR + "badges/%s.webp" % FaceSign.BADGES[office]):
			wrong += 1
	for office in ["", "finance", "speaker", "Minister of Defence"]:
		if FaceSign.badge_of(office) != "":
			wrong += 1
	return wrong

func _looks() -> int:
	var kept := Look.look
	var wrong := 0
	Look.look = ""
	wrong += _pairs(Portrait.DIR, FaceSign.DIR)
	Look.look = "d"
	wrong += _pairs(Portrait.CAST, Portrait.CAST + "signs/")
	Look.look = kept
	return wrong

func _pairs(faces: String, signs: String) -> int:
	var wrong := 0
	for seed in 600:
		var p := _person(seed)
		var face := Portrait.of(p, 40)
		var token := Portrait.sign(p)
		var image: TextureRect = token.get_child(0)
		if face._image == null or image.texture == null or face._image.resource_path.get_file() != image.texture.resource_path.get_file() or face._image.resource_path.get_base_dir() + "/" != faces or image.texture.resource_path.get_base_dir() + "/" != signs or face._flip != image.flip_h:
			wrong += 1
		face.free()
		token.free()
	return wrong

func _person(seed: int) -> Dictionary:
	return {"face": seed * 131 + 7, "female": seed % 3 == 0, "age": 36 + seed * 7 % 40, "country": seed % HOMES.size(), "role": ["politician", "minister", "officer", "cleric"][seed / 2 % 4]}

func _put(at: Vector2, who: Dictionary, side: float, colour: Variant, office := "", ring: Variant = null) -> Control:
	var w := Portrait.sign(who, side, colour, office, ring)
	w.position = at
	w.size = Vector2(side, side)
	add_child(w)
	return w

func _board() -> void:
	var offices := ["", "", "head_of_state", "army_chief", ""]
	for i in PANELS.size():
		var ground := ColorRect.new()
		ground.color = Color(PANELS[i])
		ground.position = Vector2(0, i * 440)
		ground.size = Vector2(1920, 440)
		add_child(ground)
		for j in PARTIES.size():
			for k in 2:
				var x := 16.0 + j * 190
				var y := 12.0 + i * 440 + k * 214
				_put(Vector2(x, y), _person(j * 3 + i), 96, PARTIES[j], offices[j % 5], BONE if k else null)
				for n in 4:
					_put(Vector2(x + n * 44, y + 104), _person(j * 3 + n * 5 + i), 40, PARTIES[j], offices[(n + 1) % 5], BONE if k else null)
				_put(Vector2(x + 104, y + 28), _person(j * 3 + i + 1), 40, null, "", BONE if k else null).modulate.a = 1.0 if j % 2 else 0.4
	for j in 6:
		_put(Vector2(j * 320, 1320), _person(j + 1), 320, PARTIES[j + 2])
