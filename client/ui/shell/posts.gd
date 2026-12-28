class_name Posts
extends RefCounted

const ROOMS := {
	"finance": "economy", "economy": "economy", "energy": "economy", "central_bank_governor": "economy",
	"health": "society", "education": "society", "interior": "society", "justice": "society",
	"foreign": "world", "intelligence_chief": "world", "defense": "force", "army_chief": "force",
	"head_of_state": "state", "head_of_government": "state", "speaker": "state",
}
const LARGE := 100.0
static var _held := {}
static var _when := ""

static func _stamp() -> String:
	return "%s/%d/%d" % [Game.status.get("meta", {}).get("name", ""), Game.me(), Game.date()]

static func learn() -> void:
	if _when == _stamp():
		return
	var now := _stamp()
	var r: Dictionary = await Net.ask("politics.government", {"country": Game.me()})
	if r.ok:
		take(r.result)
		_when = now

static func take(government: Dictionary) -> void:
	_held = {}
	for o in government.offices:
		if o.person != null and not _held.has(int(o.person.id)):
			_held[int(o.person.id)] = {"office": str(o.id), "name": str(o.name), "colour": str(o.party.color) if o.party != null else ""}

static func of(who: Dictionary) -> Dictionary:
	return _held.get(int(str(who.get("ref", who.get("id", -1))).get_slice(":", 1)), {})

static func token(who: Dictionary, side: float, home := -1) -> FaceSign:
	var post := of(who)
	var p := who.duplicate()
	if p.get("country") == null:
		p.country = home if home >= 0 and post.is_empty() else Game.me()
	var office := str(post.get("office", ""))
	var own: Variant = who.get("party")
	var party := str(own.color) if own is Dictionary and own.get("color") != null else str(post.get("colour", ""))
	var tone: Variant = Color(party) if party != "" else Book.ink(ROOMS[office]) if ROOMS.has(office) else Color(str(Game.defs.countries[int(p.country)].color)) if int(p.country) != Game.me() else null
	return Portrait.sign(p, side, tone, office, Look.TEXT)

static func abroad(x: Dictionary) -> int:
	return int(str(x.asks.ref).get_slice(":", 1)) if x.asks != null and str(x.asks.ref).begins_with("country:") else -1

static func face(who: Dictionary, side: float) -> Control:
	if Look.look != "d":
		return Portrait.of(who, side)
	return plate(who, side) if side >= LARGE else token(who, side)

static func plate(who: Dictionary, side: float, home := -1) -> Control:
	var c := Kit.col(0)
	c.alignment = BoxContainer.ALIGNMENT_CENTER
	var f := token(who, side * 0.62, home)
	f.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	c.add_child(f)
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", Look.box(Look.CARD, Color.TRANSPARENT, 0, 0))
	p.custom_minimum_size = Vector2(side, side)
	p.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	p.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	p.add_child(c)
	return p
