class_name EntityPicker
extends VBoxContainer

signal picked(e: Dictionary)
var kinds: Array = []
var country := -1
var start := ""
var _edit := LineEdit.new()
var _list := ItemList.new()
var _found: Array = []
var _serial := 0

static func create(k: Array, only := -1) -> EntityPicker:
	var p := EntityPicker.new()
	p.kinds = k
	p.country = only
	return p

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_edit.placeholder_text = Kit.t("ui.search")
	_edit.clear_button_enabled = true
	_edit.text = start
	_edit.text_changed.connect(func(_s: String) -> void: _search())
	_edit.focus_entered.connect(_search)
	_list.visible = false
	_list.custom_minimum_size.y = 170
	_list.item_selected.connect(_choose)
	add_child(_edit)
	add_child(_list)

func _search() -> void:
	_serial += 1
	var now := _serial
	_found = []
	var q := _edit.text.strip_edges().to_lower()
	if kinds.has("region"):
		var mine: String = Game.defs.countries[Game.me()].iso3
		for i in Game.defs.regions.size():
			var r: Dictionary = Game.defs.regions[i]
			var n := I18n.pick(r.name)
			if q == "" and r.iso3 == mine or q != "" and n.to_lower().contains(q):
				_found.append({"id": "region:%d" % i, "name": n, "country": null})
		_found = _found.slice(0, 60)
	else:
		var p := {"kinds": kinds, "search": q}
		if country >= 0:
			p.country = country
		var r: Dictionary = await Net.ask("world.search", p)
		if now != _serial or not is_inside_tree() or not r.ok:
			return
		_found = r.result
	_list.clear()
	for e in _found:
		_list.add_item(e.name + ("" if e.country == null or str(e.id).begins_with("country") else "  · " + Game.country_name(int(e.country))))
	_list.visible = not _found.is_empty()

func _choose(i: int) -> void:
	_edit.text = _found[i].name
	_list.visible = false
	picked.emit(_found[i])
