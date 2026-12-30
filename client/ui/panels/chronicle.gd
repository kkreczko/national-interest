extends PanelBase

var _min := 35.0
var _own := true

func title() -> String:
	return Kit.t("panel.chronicle")

func tabs() -> Array:
	return ["events", "history", "beside", "ties", "record"] if Look.look == "d" else ["events", "history", "record"]

func fill(t: String) -> void:
	if t == "events":
		await _events()
	elif t == "record":
		var d: Variant = await get_data("record.game")
		if d != null:
			RecordView.fill(add, section, d)
	else:
		await _history()

func _events() -> void:
	var own := CheckBox.new()
	own.text = Kit.t("ui.only_ours")
	own.button_pressed = _own
	own.toggled.connect(func(on: bool) -> void:
		_own = on
		reload())
	var level := OptionButton.new()
	for x in ["all", "important", "major"]:
		level.add_item(Kit.t("ui.events." + x))
	level.select([0.0, 35.0, 60.0].find(_min))
	level.item_selected.connect(func(i: int) -> void:
		_min = [0.0, 35.0, 60.0][i]
		reload())
	add(Kit.row([Kit.wide(own), level]))
	var q := {"since": Game.date() - 60, "min": _min}
	q.country = Game.me() if _own else null
	var list: Variant = await get_data("world.events", q)
	if list == null:
		return
	list.reverse()
	var month := -1
	for e in list.slice(0, 150):
		if int(e.date) != month:
			month = int(e.date)
			section(I18n.date(month))
		add(event_row(e))

static func event_row(e: Dictionary) -> Control:
	var c := Kit.col(2)
	c.add_child(Kit.para(e.title, 16, Look.AMBER if e.importance >= 60 else Look.TEXT, Look.ui_medium))
	if str(e.body) != "" and not str(e.body).begins_with("event."):
		c.add_child(Kit.dim(e.body, 14))
	if e.by_model:
		if e.decision != null:
			c.add_child(Kit.link(Kit.t("minds.mark"), func() -> void: Game.open_panel.emit("minds", {"decision": int(e.decision)}), 13))
		else:
			c.add_child(Kit.text(Kit.t("minds.mark"), 13, Look.TEXT_DIM, Look.serif_italic))
	if e.region != null:
		c.add_child(Kit.entity("region:%d" % int(e.region), Game.region_name(int(e.region)), 14))
	return Kit.card(c)

func _history() -> void:
	const SETS := [["approval", "stability", "mood"], ["growth", "inflation", "unemployment"], ["gdp_real"], ["population"]]
	var all: Array = []
	for s in SETS:
		all.append_array(s)
	var h: Variant = await get_data("world.history", {"metrics": all})
	if h == null:
		return
	for s in SETS:
		add(Kit.text(", ".join(s.map(func(k: String) -> String: return Kit.t("metric." + k))), 15, Look.TEXT_DIM))
		var data := {}
		for k in s:
			if h.series.has(k):
				data[k] = h.series[k]
		var ch := LineChart.new()
		add(ch)
		ch.show_series(data, int(h.start), s.size() > 1)
