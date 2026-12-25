extends VBoxContainer

var _seen := {}
var _serial := 0
static var _quiet := {}

func _ready() -> void:
	add_theme_constant_override("separation", 8)
	alignment = BoxContainer.ALIGNMENT_BEGIN
	Game.refreshed.connect(check)
	check()

func check() -> void:
	if Game.mode() != "play" or not Game.has_game():
		return
	_serial += 1
	var serial := _serial
	var r: Dictionary = await Net.ask("military.battles", {"country": Game.me()})
	if not is_inside_tree() or serial != _serial or not r.ok:
		return
	var tag := str(Game.status.get("meta", {}).get("name", "")) + "/"
	var open: Array = r.result.filter(func(x: Dictionary) -> bool: return x.active and x.side != null and int(x.lead[int(x.side)]) == Game.country() and not _quiet.has(tag + str(int(x.id))))
	Kit.clear(self)
	for x: Dictionary in open.slice(0, 2):
		add_child(_card(x, tag))
	if open.size() > 2:
		var more := Kit.button(Kit.t("ui.battle.more", {"n": open.size() - 2}), func() -> void: Game.open_panel.emit("military", {"tab": "military_battles"}))
		more.size_flags_horizontal = Control.SIZE_SHRINK_END
		add_child(more)

func _card(x: Dictionary, tag: String) -> Control:
	var k := int(x.side)
	var attack := k == int(x.attacker)
	var foe := int(x.lead[1 - k])
	var c := Kit.col(7)
	var top := Kit.row([Panels.swatch(foe, 34), Kit.para(x.name, 18, Look.IVORY, Look.caps_bold)], 10)
	c.add_child(top)
	c.add_child(Kit.para(Kit.t("ui.battle.alert_attack" if attack else "ui.battle.alert_defend", {"foe": Game.country_name(foe), "men": I18n.num(x.men[1 - k]), "ours": I18n.num(x.men[k])}), 15, Look.IVORY))
	var lead := Kit.button(Kit.t("ui.battle.command"), func() -> void: Game.open_panel.emit("battle", {"battle": int(x.id)}))
	Look.dress(lead, "seal")
	var rest := Kit.button(Kit.t("ui.battle.leave_staff"), func() -> void: _hand_over(x, tag))
	Look.dress(rest, "night")
	for b: Button in [lead, rest]:
		b.focus_mode = Control.FOCUS_NONE
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rest.tooltip_text = Kit.t("ui.battle.leave_staff_tip")
	c.add_child(Kit.row([lead, rest], 8))
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", Look.plate("dark", 18, 13))
	p.custom_minimum_size.x = 372
	p.add_child(c)
	if not _seen.has(int(x.id)):
		_seen[int(x.id)] = true
		Sound.play("matter.battle")
		p.modulate.a = 0.0
		p.create_tween().tween_property(p, "modulate:a", 1.0, 0.5)
	return p

func _hand_over(x: Dictionary, tag: String) -> void:
	_quiet[tag + str(int(x.id))] = true
	var r: Dictionary = await Net.ask("military.battle", {"battle": int(x.id)})
	if r.ok and r.result.get("plans") != null and r.result.plans[int(x.side)] != null and r.result.plans[int(x.side)].manual:
		await Net.ask("action.execute", {"action": "military.battle_order", "params": {"battle": int(x.id), "order": "auto"}, "country": Game.me()})
	check()
