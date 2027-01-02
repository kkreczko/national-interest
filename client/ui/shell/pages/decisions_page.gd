class_name DecisionsPage
extends RefCounted

const FIELDS := {
	"decide_state": ["cabinet", "politics", "state", "conflict"],
	"decide_economy": ["economy", "market", "tech"],
	"decide_society": ["society", "climate"],
	"decide_world": ["nations"],
	"decide_people": ["people"],
	"decide_force": ["military", "crisis"],
}

static func field(x: Dictionary) -> String:
	var kind := str(x.order.get("action", x.id) if x.get("order") is Dictionary else x.id).get_slice(".", 0)
	for f: String in FIELDS:
		if kind in FIELDS[f]:
			return f
	return FIELDS.keys()[0]

static func fill(p: PanelBase, tab: String) -> void:
	var got: Array = await Way.actions()
	if not p.is_inside_tree() or p.tab != tab:
		return
	var all: Array = got[1] if got[0] else Way.known()
	var mine := all.filter(func(x: Dictionary) -> bool: return field(x) == tab)
	var free := mine.filter(func(x: Dictionary) -> bool: return x.get("blocked") == null)
	p.add(Cards.skip(Kit.para(Kit.t("decisions.about"), 15, Look.TEXT_DIM)))
	_block(p, "decisions.now", free)
	_block(p, "decisions.blocked", mine.filter(func(x: Dictionary) -> bool: return x.get("blocked") != null))
	if mine.is_empty():
		p.add(Cards.skip(Kit.para(Kit.t("decisions.none"), 15)))

static func _block(p: PanelBase, head: String, list: Array) -> void:
	if list.is_empty():
		return
	p.section(Kit.t(head, {"n": list.size()}))
	list.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return str(a.title).naturalnocasecmp_to(str(b.title)) < 0)
	var sides := [Kit.col(6), Kit.col(6)]
	for i in list.size():
		sides[i % 2].add_child(Deed.of(list[i]))
	var r := Kit.row(sides, 6)
	p.add(r)
