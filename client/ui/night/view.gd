extends Control

signal closed

const TOP := 104.0
const EDGE := 26.0
const PACE := 1.5
const POLL := 5.0
const SPEEDS := [1.0, 2.0, 4.0]

var night: NightBook
var live := false
var built := false
var at := 0.0
var running := false
var speed := 0
var _rest := 0.0
var _map: NightMap
var _hall: Chamber
var _duel: Duel
var _fan: NightFan
var _board: NightBoard
var _feed := Kit.col(0)
var _told := 0
var _title := Kit.text("", 26, Look.TEXT, Look.ui_bold)
var _under := Kit.text("", 15, Look.TEXT_DIM)
var _clock := Kit.text("", 26, Look.TEXT, Look.ui_bold)
var _count := Kit.text("", 40, Look.TEXT, Look.hero)
var _line := Kit.para("", 30, Look.TEXT, Look.ui_bold)
var _odds := Kit.para("", 15, Look.TEXT_DIM)
var _here := Kit.para("", 15, Look.TEXT)
var _tools := Kit.row([], 8)
var _strip := Course.new()
var _region := -1

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_STOP
	add_to_group("night")
	var desk := ColorRect.new()
	desk.color = Look.SHEET
	desk.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(desk)
	_top()

func _top() -> void:
	var band := ColorRect.new()
	band.color = Look.PAPER
	band.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	band.offset_bottom = TOP
	add_child(band)
	var names := Kit.col(0)
	names.add_child(_title)
	names.add_child(_under)
	names.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var clock := Kit.col(0)
	clock.add_child(_clock)
	clock.add_child(Kit.text(NightBook.words("after"), 15, Look.TEXT_DIM))
	clock.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var count := Kit.row([_count, Kit.text(NightBook.words("counted.votes"), 15, Look.TEXT_DIM)], 12)
	count.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_tools.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_tools.alignment = BoxContainer.ALIGNMENT_END
	var r := Kit.row([names, Kit.fill(), clock, count, Kit.fill(), _tools], 34)
	r.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	r.offset_left = EDGE
	r.offset_right = -EDGE
	r.offset_bottom = TOP - 12.0
	add_child(r)
	_strip.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	_strip.offset_top = TOP - 14.0
	_strip.offset_bottom = TOP
	_strip.picked.connect(func(t: float) -> void:
		running = false
		show_at(t, true)
		_dress())
	add_child(_strip)

func start(country: int, ask := {}, now := false) -> bool:
	live = now
	night = await NightBook.read(country, ask)
	if not is_inside_tree():
		return false
	if night.error != "":
		if not now:
			Game.notice.emit(night.error, true)
		closed.emit()
		return false
	_title.text = NightBook.words("title", {"country": Game.country_name(int(night.g.country))})
	_under.text = "%s, %s" % [Poster.capital(str(night.g.kind_name)), I18n.date(int(night.g.date))]
	_strip.night = night
	_build()
	show_at(night.began, true)
	if not live:
		play()
	_dress()
	built = true
	return true

func hold(share: float) -> void:
	running = false
	for i in night.frames.size():
		if float(night.frames[i].counted) >= share and i >= night.began:
			show_at(float(i), true)
			break
	_dress()

func _build() -> void:
	var left := Kit.col(10)
	var from := Plate.source(self)
	if from != null:
		_map = NightMap.make(from.store, night)
		_map.size_flags_vertical = Control.SIZE_EXPAND_FILL
		_map.custom_minimum_size = Vector2(360, 300)
		_map.over.connect(func(r: int) -> void:
			_region = r
			_say_region())
		left.add_child(_map)
		left.add_child(Kit.dim(NightBook.words("map.key" if night.g.exit != null else "map.key.blind"), 13))
	_here.custom_minimum_size.y = 46.0
	left.add_child(_here)
	var middle := Kit.col(10)
	_line.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_odds.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_line.custom_minimum_size.y = 58.0
	_odds.custom_minimum_size.y = 40.0
	_line.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	middle.add_child(_line)
	middle.add_child(_odds)
	if night.chief:
		_duel = Duel.new()
		_duel.night = night
		middle.add_child(_duel)
	else:
		_hall = Chamber.of([], int(night.g.seats_total), int(night.g.majority))
		_hall.custom_minimum_size = Vector2(420, 330)
		_hall.size_flags_vertical = Control.SIZE_EXPAND_FILL
		_hall.size_flags_stretch_ratio = 1.15
		middle.add_child(_hall)
		middle.add_child(Kit.dim(NightBook.words("hall.key"), 13))
	_fan = NightFan.make(night, 300.0)
	_fan.size_flags_vertical = Control.SIZE_EXPAND_FILL
	if night.g.exit != null:
		middle.add_child(Kit.heading(NightBook.words("fan.votes" if night.chief else "fan")))
		middle.add_child(_fan)
	var right := Kit.col(12)
	_board = NightBoard.make(night)
	right.add_child(_board)
	if not night.g.ruled.is_empty():
		right.add_child(Kit.dim(NightBook.words("board.key"), 13))
	right.add_child(Kit.heading(NightBook.words("feed")))
	right.add_child(Kit.scroll(_feed))
	var all := HBoxContainer.new()
	all.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	all.offset_top = TOP + 20.0
	all.offset_left = EDGE
	all.offset_right = -EDGE
	all.offset_bottom = -EDGE
	all.add_theme_constant_override("separation", 34)
	for x: Array in [[left, 1.0], [middle, 1.1], [right, 0.92]]:
		x[0].size_flags_horizontal = Control.SIZE_EXPAND_FILL
		x[0].size_flags_vertical = Control.SIZE_EXPAND_FILL
		x[0].size_flags_stretch_ratio = x[1]
		x[0].custom_minimum_size.x = 1.0
		all.add_child(x[0])
	add_child(all)

func play() -> void:
	if at >= night.last():
		show_at(night.began, true)
	running = true
	_rest = POLL if at <= night.began + 0.001 else 0.0
	_dress()

func finish() -> void:
	running = false
	show_at(night.last(), true)
	_dress()

func _process(dt: float) -> void:
	if not running or night == null:
		return
	if _rest > 0.0:
		_rest -= dt * SPEEDS[speed]
		return
	show_at(minf(at + dt * SPEEDS[speed] / PACE, night.last()))
	if at >= night.last():
		running = false
		_dress()

func _dress() -> void:
	Kit.clear(_tools)
	var over := at >= night.last()
	var waits := live and not running and at <= night.began + 0.001
	if waits:
		_tools.add_child(Kit.button(NightBook.words("watch"), play, true))
		_tools.add_child(Kit.button(NightBook.words("skip"), finish))
		return
	if over:
		_tools.add_child(Kit.button(NightBook.words("again"), play))
	else:
		_tools.add_child(Kit.button(NightBook.words("stop" if running else "go"), func() -> void:
			if running:
				running = false
				_dress()
			else:
				play()))
		_tools.add_child(Kit.button(NightBook.words("speed", {"n": I18n.num(SPEEDS[speed], 0)}), func() -> void:
			speed = (speed + 1) % SPEEDS.size()
			_dress()))
		_tools.add_child(Kit.button(NightBook.words("skip"), finish))
	_tools.add_child(Kit.button(NightBook.words("leave"), func() -> void: closed.emit(), over))

func show_at(t: float, jump := false) -> void:
	at = t
	var share := night.counted(t)
	_count.text = I18n.percent(share, 0 if share >= 1.0 else 1)
	_clock.text = NightBook.clock(night.hour(t))
	_strip.at = t
	_strip.queue_redraw()
	if _map:
		_map.show_at(t)
	_fan.at = t
	_fan.queue_redraw()
	_board.show_at(t, jump)
	var a := night.ahead(t)
	if _hall:
		_seat(a, share)
	if _duel:
		_duel.show_at(t)
	_speak(a, share)
	_say_region()
	_tell(jump)

func _seat(a: Dictionary, share: float) -> void:
	var list := range(night.parties.size())
	list.sort_custom(func(x: int, y: int) -> bool: return night.parties[x].party.views[0] < night.parties[y].party.views[0])
	var out: Array = []
	if not a.is_empty():
		var due := int(night.g.seats_total)
		var part: Array = list.map(func(i: int) -> int: return int(night.parties[i].seats) if share >= 1.0 else roundi(a.seats[i][1]))
		var sum: int = part.reduce(func(n: int, x: int) -> int: return n + x, 0)
		while sum != due and sum > 0:
			var k := part.find(part.max())
			part[k] += signi(due - sum)
			sum += signi(due - sum)
		for k in list.size():
			if part[k] > 0:
				out.append({"color": night.parties[list[k]].party.color, "seats": part[k], "firm": part[k] if share >= 1.0 else mini(part[k], floori(a.seats[list[k]][0]))})
	elif share >= 1.0:
		for i: int in list:
			if int(night.parties[i].seats) > 0:
				out.append({"color": night.parties[i].party.color, "seats": int(night.parties[i].seats)})
	if out.is_empty():
		out = [{"color": Look.RULE.to_html(false), "seats": int(night.g.seats_total), "firm": 0}]
	_hall.groups = out
	_hall.queue_redraw()

func _speak(a: Dictionary, share: float) -> void:
	var known := night.known(at)
	for want: String in ["elected", "majority", "keeps", "loses", "hung", "first"]:
		for m: Dictionary in known:
			if m.claim == want:
				_line.text = night.claim(m)
				_odds.text = NightBook.words("sure") if share < 1.0 else NightBook.words("done", {"n": I18n.percent(float(night.g.turnout), 1)})
				return
	if a.is_empty():
		_line.text = NightBook.words("closed" if share <= 0.0 else "coming")
		_odds.text = NightBook.words("closed.about" if night.g.exit != null else "closed.blind")
		return
	var best: int = a.lead.find(a.lead.max())
	_line.text = NightBook.words("ahead", {"party": night.parties[best].party.name})
	if night.chief:
		_odds.text = NightBook.words("chance.elected", {"n": _chance(a.lead[best])})
	else:
		var say := PackedStringArray([NightBook.words("chance.first", {"n": _chance(a.lead[best])})])
		if not night.g.ruled.is_empty():
			say.append(NightBook.words("chance.stays", {"n": _chance(a.stays)}))
		if a.majority[best] >= 0.01 and not (night.g.ruled.size() == 1 and int(night.g.ruled[0]) == best):
			say.append(NightBook.words("chance.majority", {"party": night.short(best), "n": _chance(a.majority[best])}))
		_odds.text = "   ".join(say)

func _chance(v: float) -> String:
	return NightBook.words("chance.most") if v > 0.99 else NightBook.words("chance.least") if v < 0.01 else I18n.percent(v, 0)

func _say_region() -> void:
	if _region < 0:
		_here.text = NightBook.words("region.none") if _map else ""
		return
	var x := night.region(at, _region)
	var said: Array = x.votes if float(x.counted) > 0.0 else x.exit
	var list := range(said.size()).filter(func(i: int) -> bool: return float(said[i]) >= 0.01)
	list.sort_custom(func(i: int, j: int) -> bool: return float(said[i]) > float(said[j]))
	var parts := list.slice(0, 5).map(func(i: int) -> String: return "%s %s" % [night.short(i), I18n.percent(float(said[i]), 1)])
	_here.text = "%s, %s\n%s" % [night.regions[_region].name, NightBook.words("counted", {"n": I18n.percent(float(x.counted), 0)}) if float(x.counted) > 0.0 else NightBook.words("region.poll"), "   ".join(parts)]

func _tell(jump: bool) -> void:
	var known := night.known(at)
	var say: Array = []
	if night.g.exit != null and not night.ahead(at).is_empty():
		var best: int = range(night.parties.size()).reduce(func(m: int, i: int) -> int: return i if float(night.g.exit.votes[i]) > float(night.g.exit.votes[m]) else m, 0)
		say.append([night.frames[night.began].hour, NightBook.words("feed.poll", {"party": night.parties[best].party.name, "n": I18n.percent(float(night.g.exit.votes[best]), 1), "people": I18n.num(float(night.g.exit.people), 0), "stations": I18n.num(float(night.g.exit.stations), 0)})])
	for m: Dictionary in known:
		say.append([m.hour, night.claim(m)])
	if at >= night.last():
		say.append([night.frames.back().hour, NightBook.words("feed.end")])
	if say.size() < _told or jump:
		Kit.clear(_feed)
		_told = 0
	for k in range(_told, say.size()):
		var hour := Kit.fixed(Kit.text(NightBook.clock(float(say[k][0])), 15, Look.TEXT_DIM, Look.ui_medium), 96)
		hour.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		var r := Kit.row([hour, Kit.wide(Kit.para(say[k][1], 15))], 12)
		var pad := MarginContainer.new()
		pad.add_theme_constant_override("margin_top", 6)
		pad.add_theme_constant_override("margin_bottom", 6)
		pad.add_child(r)
		_feed.add_child(pad)
		_feed.move_child(pad, 0)
		if not jump:
			pad.modulate.a = 0.0
			pad.create_tween().tween_property(pad, "modulate:a", 1.0, 0.6)
	_told = say.size()

func _unhandled_input(e: InputEvent) -> void:
	if e is InputEventKey and e.pressed and not e.echo and night != null:
		if e.keycode == KEY_SPACE:
			if running:
				running = false
				_dress()
			else:
				play()
		elif e.keycode == KEY_ESCAPE:
			if live and at < night.last():
				finish()
			else:
				closed.emit()
		else:
			return
		get_viewport().set_input_as_handled()

class Course extends Control:
	signal picked(t: float)
	var night: NightBook
	var at := 0.0

	func _ready() -> void:
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND

	func _draw() -> void:
		draw_rect(Rect2(0, size.y - 5.0, size.x, 5), Look.NIGHT_RULE)
		if night == null:
			return
		draw_rect(Rect2(0, size.y - 5.0, size.x * night.counted(at), 5), Look.TEXT)
		for m: Dictionary in night.known(at):
			var x := size.x * night.counted(night.place_of(float(m.hour)))
			draw_rect(Rect2(x - 1.5, 2, 3, size.y - 2.0), Look.TEXT)

	func _gui_input(e: InputEvent) -> void:
		if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT and night != null:
			var want: float = e.position.x / size.x
			for i in night.frames.size():
				if float(night.frames[i].counted) >= want:
					picked.emit(float(i))
					return

class Duel extends Control:
	var night: NightBook
	var at := 0.0

	func _ready() -> void:
		custom_minimum_size = Vector2(420, 250)
		size_flags_vertical = Control.SIZE_EXPAND_FILL
		size_flags_horizontal = Control.SIZE_EXPAND_FILL

	func show_at(t: float) -> void:
		at = t
		queue_redraw()

	func _draw() -> void:
		var v := night.votes(at)
		var a := night.ahead(at)
		var two: Array = night.order.slice(0, 2)
		two.sort()
		var tall := 84.0
		var y := size.y * 0.5
		draw_rect(Rect2(0, y, size.x, tall), Look.NIGHT_RULE)
		var some := night.counted(at) > 0.0
		for k in two.size():
			var i: int = two[k]
			var share: float = v[i] if some else float(a.votes[i][1]) if not a.is_empty() else 0.0
			var tone := night.tone(i)
			var wide := size.x * share
			var bar := Rect2(0.0 if k == 0 else size.x - wide, y, wide, tall)
			if some:
				draw_rect(bar, tone)
			else:
				draw_rect(bar, Color(tone, 0.3))
				draw_rect(bar, tone, false, 3.0)
			var how := HORIZONTAL_ALIGNMENT_LEFT if k == 0 else HORIZONTAL_ALIGNMENT_RIGHT
			var x := 0.0 if k == 0 else size.x * 0.5
			Drawn.put(self, Look.ui_bold, Vector2(x, y - 76.0), str(night.parties[i].party.name), how, size.x * 0.5 - 12.0, 22, tone)
			if share > 0.0:
				Drawn.put(self, Look.hero, Vector2(x, y - 18.0), I18n.percent(share, 1), how, size.x * 0.5 - 12.0, 52, Look.TEXT)
		draw_rect(Rect2(size.x * 0.5 - 1.5, y - 10.0, 3, tall + 20.0), Look.TEXT)
		Drawn.put(self, Look.ui_medium, Vector2(size.x * 0.5 - 100.0, y + tall + 28.0), NightBook.words("line.half"), HORIZONTAL_ALIGNMENT_CENTER, 200, 13, Look.TEXT_DIM)
