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
static var _known := {}
static var _when := ""
static var _leader := {}

static func _stamp() -> String:
	return "%s/%d/%d" % [Game.status.get("meta", {}).get("name", ""), Game.me(), Game.date()]

static func learn() -> void:
	if _when == _stamp():
		return
	var now := _stamp()
	var r: Dictionary = await Net.ask("politics.government", {"country": Game.me()})
	var g: Dictionary = await Net.ask("people.list", {"country": Game.me(), "office": true, "limit": 60})
	if g.ok:
		_known = {}
		for x in g.result.people:
			_known[_id(x)] = x
	var s: Dictionary = await Net.ask("people.skin", {"country": Game.me()})
	Office.skin = str(s.result.skin) if s.ok else ""
	if r.ok:
		take(r.result)
		_when = now

static func leads(who: Dictionary) -> bool:
	return not _leader.is_empty() and _id(who) == _id(_leader)

static func leader() -> Dictionary:
	return _settled(_leader, Game.me()) if not _leader.is_empty() and known(_leader) else {}

static func known(who: Dictionary) -> bool:
	return who.get("face") != null or _known.has(_id(who))

static func _id(who: Dictionary) -> int:
	return int(str(who.get("ref", who.get("id", -1))).get_slice(":", 1))

static func take(government: Dictionary) -> void:
	_held = {}
	_leader = government.leader if government.get("leader") is Dictionary else {}
	for o in government.offices:
		if o.person != null and not _held.has(int(o.person.id)):
			_held[int(o.person.id)] = {"office": str(o.id), "name": str(o.name), "colour": str(o.party.color) if o.party != null else ""}

static func of(who: Dictionary) -> Dictionary:
	return _held.get(_id(who), {})

static func _settled(who: Dictionary, home: int) -> Dictionary:
	var p := who.duplicate()
	var file: Dictionary = _known.get(_id(who), {})
	for k: String in ["face", "female", "age", "role"]:
		if p.get(k) == null and file.has(k):
			p[k] = file[k]
	if p.get("country") == null:
		p.country = home if home >= 0 and of(who).is_empty() else Game.me()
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

static func face(who: Dictionary, side: float, room := "") -> Control:
	return plate(who, side, -1, room) if side >= LARGE else token(who, side)

static func plate(who: Dictionary, side: float, home := -1, room := "") -> Control:
	var c := Kit.col(0)
	c.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	c.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	c.add_child(Portrait.of(_settled(who, home), int(side), room))
	var band := ColorRect.new()
	var ink: Variant = tone(who, home)
	band.color = Look.lift(ink, Look.SHEET) if ink != null else Look.RULE
	band.custom_minimum_size = Vector2(side, BAND)
	c.add_child(band)
	return c
