extends PanelBase

var _draft := {}
var _knobs := {}
var _domain := ""

func title() -> String:
	return Kit.t("panel.law")

func tabs() -> Array:
	return ["parliament", "parties", "new_law", "programme", "policies", "bills", "laws", "elections", "trail", "night", "sway"]

func fill(t: String) -> void:
	match t:
		"programme":
			var x := Programme.new()
			x.panel = self
			add(x)

func _interpret(text: String, out: VBoxContainer) -> void:
	if text.strip_edges() == "" or Asking.law.running:
		return
	_read(text)
	_follow(out)

static func _read(text: String) -> void:
	var a := Asking.law
	var r: Dictionary = await a.ask("law.translate", {"text": text, "country": Game.me()}, text, text)
	if Asking.stopped(r):
		return
	var note := ""
	if not r.ok:
		note = Kit.t("ui.law.simple")
		r = await Net.ask("politics.draft", {"text": text, "country": Game.me()})
	elif str(r.result.get("by", "")) == "rules":
		note = Kit.t("ui.law.simple")
		if r.result.get("note") != null:
			note = Kit.t("ui.law.model_failed", {"why": I18n.error(str(r.result.note))})
	if not a.running:
		a.kept = {"text": text, "error": r.error} if not r.ok else {"actions": r.result.get("actions", []), "text": text, "title": r.result.title, "ops": r.result.ops, "changes": r.result.get("described", r.result.get("changes", [])), "unsupported": r.result.unsupported, "unread": r.result.get("unread", []), "note": note, "explanation": r.result.get("explanation", "")}
	a.changed.emit()
	if a.kept.get("shown", false):
		return
	Game.notice.emit(Kit.t("asking.law.ready"), false)

func _follow(out: VBoxContainer) -> void:
	var a := Asking.law
	Kit.clear(out)
	var steps := Kit.col(8)
	out.add_child(steps)
	out.add_child(AskingLine.of(a))
	out.add_child(Kit.dim(Kit.t("asking.law.leave"), 13))
	var hear := func() -> void:
		Kit.clear(steps)
		for x in a.parts:
			steps.add_child(DraftPage.change(str(x)))
	hear.call()
	a.changed.connect(hear)
	steps.tree_exiting.connect(func() -> void:
		if a.changed.is_connected(hear):
			a.changed.disconnect(hear))
	var r: Dictionary = await a.done
	if not Asking.stopped(r):
		await a.changed
	if not is_instance_valid(out) or not out.is_inside_tree():
		return
	Kit.clear(out)
	_take(out)

func _take(out: VBoxContainer) -> void:
	var k: Dictionary = Asking.law.kept
	if k.is_empty():
		return
	k["shown"] = true
	if k.has("error"):
		out.add_child(Kit.para(k.error, 15, Look.AMBER))
		return
	_draft = k
	_show_draft(out)

func _show_draft(out: VBoxContainer) -> void:
	DraftPage.read(self, out)

func _digits(p: Dictionary, k: float) -> int:
	var span: float = (p.max - p.min) * k
	return 2 if span <= 5 else (1 if span <= 100 else 0)

func _changed() -> void:
	var head := Kit.t("shell.policies.changes")
	withdraw(head)
	if _knobs.is_empty() or not Game.can_act():
		return
	var ops: Array = []
	for id in _knobs:
		ops.append({"op": "set_policy", "policy": id, "value": _knobs[id].value})
	var names: Array = _knobs.values().map(func(x: Dictionary) -> String: return x.name)
	offer([{"id": "", "title": Kit.t("shell.policies.vote"), "text": ", ".join(names), "main": true, "run": func() -> void: Game.open_panel.emit("sheet", {"title": Kit.t("shell.policies.changes"), "inner": LawVote.create({"title": Kit.t("ui.law.change_title", {"what": ", ".join(names.slice(0, 3))}), "ops": ops, "text": ""})})}, {"id": "", "title": Kit.t("ui.law.reset"), "text": "", "run": func() -> void:
		_knobs.clear()
		reload()}], head, true)

func _offer(bill: int, party: Dictionary) -> void:
	var r: Dictionary = await Net.ask("politics.offer", {"bill": bill, "party": party.ref, "country": Game.me()})
	if not r.ok:
		Game.notice.emit(r.error, true)
	elif r.result == null:
		Game.notice.emit(Kit.t("ui.no_offer", {"party": party.name}), true)
	else:
		Game.open_panel.emit("action", {"action": "politics.negotiate", "params": r.result.params})
