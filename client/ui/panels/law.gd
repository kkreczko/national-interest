extends PanelBase

var _draft := {}
var _knobs := {}
var _domain := ""
var _go: Button

func title() -> String:
	return Kit.t("panel.law")

func tabs() -> Array:
	return ["parliament", "parties", "new_law", "programme", "policies", "bills", "laws", "elections", "trail", "night", "sway"]

func fill(t: String) -> void:
	match t:
		"programme": add(Programme.new())

func _interpret(text: String, out: VBoxContainer) -> void:
	if text.strip_edges() == "" or _go.disabled:
		return
	_go.disabled = true
	Kit.clear(out)
	out.add_child(Kit.dim(Kit.t("ui.law.reading"), 15))
	var r: Dictionary = await Net.ask("law.translate", {"text": text, "country": Game.me()})
	var note := ""
	if not r.ok:
		note = Kit.t("ui.law.simple")
		r = await Net.ask("politics.draft", {"text": text, "country": Game.me()})
	if not is_instance_valid(out) or not out.is_inside_tree():
		return
	_go.disabled = false
	Kit.clear(out)
	if not r.ok:
		out.add_child(Kit.para(r.error, 15, Look.AMBER))
		return
	if str(r.result.get("by", "")) == "rules":
		note = Kit.t("ui.law.simple")
		if r.result.get("note") != null:
			note = Kit.t("ui.law.model_failed", {"why": I18n.error(str(r.result.note))})
	_draft = {"actions": r.result.get("actions", []), "text": text, "title": r.result.title, "ops": r.result.ops, "changes": r.result.get("described", r.result.get("changes", [])), "unsupported": r.result.unsupported, "unread": r.result.get("unread", []), "note": note, "explanation": r.result.get("explanation", "")}
	_show_draft(out)

func _show_draft(out: VBoxContainer) -> void:
	DraftPage.read(self, out)

func _digits(p: Dictionary, k: float) -> int:
	var span: float = (p.max - p.min) * k
	return 2 if span <= 5 else (1 if span <= 100 else 0)

func _changed_card(box: VBoxContainer) -> void:
	Kit.clear(box)
	if _knobs.is_empty():
		return
	var ops: Array = []
	for id in _knobs:
		ops.append({"op": "set_policy", "policy": id, "value": _knobs[id].value})
	var names: Array = _knobs.values().map(func(x: Dictionary) -> String: return x.name)
	box.add_child(LawVote.create({"title": Kit.t("ui.law.change_title", {"what": ", ".join(names.slice(0, 3))}), "ops": ops, "text": ""}))
	box.add_child(Kit.button(Kit.t("ui.law.reset"), func() -> void:
		_knobs.clear()
		reload()))

func _offer(bill: int, party: Dictionary) -> void:
	var r: Dictionary = await Net.ask("politics.offer", {"bill": bill, "party": party.ref, "country": Game.me()})
	if not r.ok:
		Game.notice.emit(r.error, true)
	elif r.result == null:
		Game.notice.emit(Kit.t("ui.no_offer", {"party": party.name}), true)
	else:
		Game.open_panel.emit("action", {"action": "politics.negotiate", "params": r.result.params})
