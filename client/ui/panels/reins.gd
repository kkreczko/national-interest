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
	var line: Array = []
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
		line.append(Kit.row([Kit.number("%d." % (k + 1), Look.TEXT_DIM, 18, "government_priorities"), choice(ranks, now[k] if k < now.size() else "", set_rank, 200)], 5))
	p.add(Cards.attach(Kit.para(", ".join(now.map(func(id: String) -> String: return g.ranks.filter(func(r: Dictionary) -> bool: return r.id == id).map(func(r: Dictionary) -> String: return str(r.name)).front())) if not now.is_empty() else Kit.t("ui.reins.none"), 16, Look.TEXT, Look.ui_medium), "government_priorities"))
	if Game.can_act():
		p.offer(line, Kit.t("ui.reins.priorities"))

static func deed_text(d: Dictionary) -> String:
	return str(d.text) if str(d.text) != "" else str(d.title)

static func _orders(p: PanelBase, g: Dictionary) -> void:
	for x in g.orders:
		p.add(p.pick(Cards.attach(Kit.para(first(x.text), 16), "cabinet_orders"), "order:%s" % x.id, str(x.text), [_press(p, Kit.t("ui.reins.lift"), "lift", {"id": x.id})] if Game.can_act() else []))
	if g.orders.is_empty():
		p.add(Cards.skip(Kit.dim(Kit.t("ui.none"), 14)))
	var more: Array = []
	for x in g.presets:
		if x.on:
			continue
		if x.scaled:
			var b := Kit.button(x.text, func() -> void: Game.open_panel.emit("action", {"action": "cabinet.instruct", "params": {"order": x.id, "value": x.value}}))
			b.disabled = not Game.can_act()
			more.append(Cards.attach(b, "action.cabinet.instruct", "", {"order": x.id, "value": x.value}))
		else:
			more.append(_press(p, x.text, "instruct", {"order": x.id}))
	p.offer(more, Kit.t("ui.reins.add"))

static func _cost(x: Dictionary) -> Control:
	var out := Kit.flow([], 14)
	if x.cost.capital > 0:
		out.add_child(Kit.term(Kit.t("ui.reins.capital", {"n": I18n.num(x.cost.capital, 0)}), "capital", 14, Look.TEXT_DIM))
	if x.cost.money > 0:
		out.add_child(Kit.term(I18n.local(x.cost.money), "treasury", 14, Look.TEXT_DIM))
	if x.get("success") != null:
		out.add_child(Kit.text(Kit.t("ui.reins.odds", {"p": I18n.percent(x.success, 0)}), 14, Look.TEXT_DIM))
	return out
