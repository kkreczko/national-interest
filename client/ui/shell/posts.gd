class_name Posts
extends RefCounted

const ROOMS := {
	"finance": "economy", "economy": "economy", "energy": "economy", "central_bank_governor": "economy",
	"health": "society", "education": "society", "interior": "society", "justice": "society",
	"foreign": "world", "intelligence_chief": "world", "defense": "force", "army_chief": "force",
	"head_of_state": "state", "head_of_government": "state", "speaker": "state",
}
const LARGE := 100.0
const BAND := 7.0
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

static func _settled(who: Dictionary, home: int) -> Dictionary:
	var p := who.duplicate()
	if p.get("country") == null:
		p.country = home if home >= 0 and of(who).is_empty() else Game.me()
	if p.get("role") == null and str(of(who).get("office", "")) == "army_chief":
		p.role = "officer"
	return p

static func tone(who: Dictionary, home := -1) -> Variant:
	var post := of(who)
	var office := str(post.get("office", ""))
	var own: Variant = who.get("party")
	var party := str(own.color) if own is Dictionary and own.get("color") != null else str(post.get("colour", ""))
	if party != "":
		return Color(party)
	if ROOMS.has(office):
		return Book.ink(ROOMS[office])
	var c := int(_settled(who, home).country)
	return Color(str(Game.defs.countries[c].color)) if c != Game.me() else null

static func token(who: Dictionary, side: float, home := -1) -> FaceSign:
	return Portrait.sign(_settled(who, home), side, tone(who, home), str(of(who).get("office", "")), Look.TEXT)

static func abroad(x: Dictionary) -> int:
	return int(str(x.asks.ref).get_slice(":", 1)) if x.asks != null and str(x.asks.ref).begins_with("country:") else -1

static func face(who: Dictionary, side: float) -> Control:
	if Look.look != "d":
		return Portrait.of(who, side)
	return plate(who, side) if side >= LARGE else token(who, side)

static func plate(who: Dictionary, side: float, home := -1) -> Control:
	var c := Kit.col(0)
	c.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	c.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	c.add_child(Portrait.of(_settled(who, home), int(side)))
	var band := ColorRect.new()
	var ink: Variant = tone(who, home)
	band.color = Look.lift(ink, Look.SHEET) if ink != null else Look.RULE
	band.custom_minimum_size = Vector2(side, BAND)
	c.add_child(band)
	return c
