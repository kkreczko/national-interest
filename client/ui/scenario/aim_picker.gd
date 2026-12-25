class_name AimPicker
extends VBoxContainer

signal changed(value: Variant)
var _states: Array = []
var _groups: Array = []
var _rest := {}
var _chips := Kit.flow([], 6)
var _one := false
var _nobody := ""

static func create(value: Variant, one := false, nobody := "") -> AimPicker:
	var p := AimPicker.new()
	p._one = one
	p._nobody = nobody
	if value is String:
		p._states = [value]
	elif value is Dictionary:
		p._states = value.get("states", []).duplicate()
		p._groups = value.get("groups", []).duplicate()
		if value.get("world", false):
			p._groups.append("world")
		for k in value:
			if not k in ["states", "groups", "world"]:
				p._rest[k] = value[k]
	return p

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 6)
	add_child(_chips)
	var pick := EntityPicker.create(["country"])
	pick.picked.connect(func(e: Dictionary) -> void:
		var iso: String = Game.defs.countries[Draft.state(str(e.id))].iso3
		if _one:
			_states = [iso]
			_groups = []
		elif not _states.has(iso):
			_states.append(iso)
		_show(true))
	if _one:
		add_child(pick)
	else:
		var names := GodPlan.sets()
		var o := OptionButton.new()
		o.fit_to_longest_item = false
		o.clip_text = true
		o.add_item(Kit.t("god.add_set"))
		for n: String in names:
			o.add_item(GodPlan.group_text(n))
		o.item_selected.connect(func(i: int) -> void:
			if i > 0 and not _groups.has(names[i - 1]):
				_groups.append(names[i - 1])
			o.select(0)
			_show(true))
		add_child(Kit.row([Kit.wide(pick), Kit.wide(o)]))
	_show(false)

func value() -> Variant:
	if _states.is_empty() and _groups.is_empty() and _rest.is_empty():
		return null
	if _states.size() == 1 and _groups.is_empty() and _rest.is_empty():
		return _states[0]
	var out := _rest.duplicate()
	var sets := _groups.duplicate()
	if sets.has("world"):
		out.world = true
		sets.erase("world")
	if not sets.is_empty():
		out.groups = sets
	if not _states.is_empty():
		out.states = _states
	return out

func _show(tell: bool) -> void:
	Kit.clear(_chips)
	for list: Array in [_states, _groups]:
		for x in list:
			var b := Kit.button((GodPlan.target_text(str(x)) if list == _states else GodPlan.group_text(str(x))) + "  ×", func() -> void:
				list.erase(x)
				_show(true))
			Cards.skip(b)
			_chips.add_child(b)
	_chips.visible = _chips.get_child_count() > 0 or _nobody != ""
	if _chips.get_child_count() == 0 and _nobody != "":
		_chips.add_child(Kit.text(_nobody, 15, Look.TEXT_DIM))
	if tell:
		changed.emit(value())
