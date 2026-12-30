class_name Emblems
extends RefCounted

const GROUPS := {"workers": "worker", "farmers": "farmer", "service_workers": "waiter", "middle_class": "clerk", "professionals": "engineer", "public_servants": "official", "entrepreneurs": "owner", "students": "student", "retirees": "pensioner", "jobless": "jobless"}
const ISSUES := {"change": "ballot", "corruption": "case", "crime": "bars", "deficit": "coins", "energy": "bolt", "freedom": "chain", "health": "bed", "housing": "house", "incomes": "coin", "inequality": "scales", "jobs": "jobless", "migration": "refugee", "officials": "stamp", "prices": "price", "prisons": "prisoner", "schools": "book", "war": "brigade"}
const MARKS := {"freedom": "chain", "hyperinflation": "price", "occupation": "soldier", "plague": "germ", "prosperity": "growth", "repression": "bars", "revolution": "banner", "slump": "jobless", "war": "brigade"}
const FAITHS := {"catholic": "rood", "protestant": "rood", "orthodox": "rood", "other_christian": "rood", "sunni": "crescent", "shia": "crescent", "other_muslim": "crescent", "jewish": "hexagram", "hindu": "lotus", "buddhist": "wheel", "folk": "tree", "none": "circle", "other": "candle"}
const DISASTERS := {"accident": "blast", "cold_wave": "snow", "drought": "crops", "earthquake": "quake", "epidemic": "germ", "flood": "flood", "heat_wave": "sun", "hurricane": "storm", "wildfire": "fire"}
const DEFENCES := {"levees": "levee", "reservoirs": "dam", "rescue": "engine", "warning": "siren", "insurance": "umbrella", "quakes": "house", "grid": "bolt"}
const RULES := {"borders": "gate", "lockdown": "house", "testing": "tube", "masks": "mask", "mandate": "needle", "secrecy": "eye", "schools": "book"}
const CARE := {"antibiotics": "pill", "food": "bowl", "mind": "heart", "pay": "coins", "screening": "tube", "training": "student", "vaccination": "needle"}
const BODIES := {
	"pensions": "pensioner", "farm_pensions": "farmer", "health": "bed", "police": "shield", "courts": "scales", "prisons": "bars", "schools": "book", "universities": "student", "kindergartens": "child", "army": "soldier",
	"fire_service": "engine", "railways": "wagon", "public_transport": "bus", "post": "envelope", "public_media": "antenna", "social_care": "heart", "social_aid": "hand", "water": "drop", "roads": "road", "forests": "tree",
	"employment_offices": "jobless", "tax_office": "coins", "intelligence": "eye", "border_guard": "gate", "culture": "pillar", "grid": "bolt",
}

static func of(table: Dictionary, key: Variant, spare := "state") -> String:
	return str(table.get(str(key).trim_prefix("issue."), spare))
