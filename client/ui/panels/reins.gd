class_name Reins
extends RefCounted

static func do(p: PanelBase, action: String, params: Dictionary) -> void:
	var r: Dictionary = await Game.act("cabinet." + action, params)
	if r.ok and is_instance_valid(p) and p.is_inside_tree():
		p.reload()

static func _press(p: PanelBase, label: String, action: String, params: Dictionary, primary := false) -> Button:
	var b := Kit.button(label, func() -> void: do(p, action, params), primary)
	b.disabled = not Game.can_act()
	Cards.attach(b, "action.cabinet." + action, "", params)
	return b

static func first(s: String) -> String:
	return s.left(1).to_upper() + s.substr(1)

static func choice(list: Array, now: String, f: Callable, width := 150) -> OptionButton:
	var o := OptionButton.new()
	for i in list.size():
		o.add_item(str(list[i].name))
		o.set_item_metadata(i, str(list[i].id))
		if str(list[i].id) == now:
			o.select(i)
	o.custom_minimum_size.x = width
	o.disabled = not Game.can_act()
	o.item_selected.connect(func(i: int) -> void: f.call(str(o.get_item_metadata(i))))
	return o

static func _priorities(p: PanelBase, g: Dictionary) -> void:
	var line := Kit.flow([], 10)
	var ranks: Array = [{"id": "", "name": Kit.t("ui.reins.none")}] + g.ranks
	var now: Array = g.priorities.duplicate()
	for k in 3:
		var set_rank := func(id: String) -> void:
			var next: Array = now.duplicate()
			while next.size() <= k:
				next.append("")
			next[k] = id
			var q := {}
			var names := ["first", "second", "third"]
			for x in next:
				if x != "" and not q.values().has(x):
					q[names[q.size()]] = x
			do(p, "priorities", q)
		line.add_child(Kit.row([Kit.number("%d." % (k + 1), Look.TEXT_DIM, 18, "government_priorities"), choice(ranks, now[k] if k < now.size() else "", set_rank, 170)], 5))
	p.add(line)

static func deed_text(d: Dictionary) -> String:
	return str(d.text) if str(d.text) != "" else str(d.title)

static func _orders(p: PanelBase, g: Dictionary) -> void:
	for x in g.orders:
		p.add(Kit.row([Cards.attach(Kit.para(first(x.text), 16), "cabinet_orders"), _press(p, Kit.t("ui.reins.lift"), "lift", {"id": x.id})], 8))
	p.add(Kit.dim(Kit.t("ui.reins.add"), 14))
	var more := Kit.flow([], 6)
	for x in g.presets:
		if x.on:
			continue
		if x.scaled:
			var b := Kit.button(x.text, func() -> void: Game.open_panel.emit("action", {"action": "cabinet.instruct", "params": {"order": x.id, "value": x.value}}))
			b.disabled = not Game.can_act()
			more.add_child(Cards.attach(b, "action.cabinet.instruct", "", {"order": x.id, "value": x.value}))
		else:
			more.add_child(_press(p, x.text, "instruct", {"order": x.id}))
	p.add(more)

static func _cost(x: Dictionary) -> Control:
	var out := Kit.flow([], 14)
	if x.cost.capital > 0:
		out.add_child(Kit.term(Kit.t("ui.reins.capital", {"n": I18n.num(x.cost.capital, 0)}), "capital", 14, Look.TEXT_DIM))
	if x.cost.money > 0:
		out.add_child(Kit.term(I18n.local(x.cost.money), "treasury", 14, Look.TEXT_DIM))
	if x.get("success") != null:
		out.add_child(Kit.text(Kit.t("ui.reins.odds", {"p": I18n.percent(x.success, 0)}), 14, Look.TEXT_DIM))
	return out
