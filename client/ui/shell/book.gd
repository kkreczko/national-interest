class_name Book
extends RefCounted

const DOMAINS := [
	{"id": "state", "sign": "state", "areas": [
		{"id": "government", "of": "cabinet", "tabs": ["government", "majority", "matters", "reins", "delivery", "offices", "succession", "pillars", "pledges", "assessment", "report", "ask", "speech"]},
		{"id": "law", "of": "law", "tabs": ["parliament", "parties", "elections", "programme", "new_law", "bills", "laws", "policies"]},
		{"id": "powers", "of": "powers", "tabs": ["president", "upper", "committees", "court", "regions"]},
		{"id": "people", "of": "people", "tabs": ["list", "conversations", "media"]},
	]},
	{"id": "economy", "sign": "factory", "areas": [
		{"id": "budget", "of": "budget", "tabs": ["revenue", "taxes", "spending", "bank", "currency", "build"]},
		{"id": "economy", "of": "economy", "tabs": ["overview", "market", "industry", "firms", "trade", "energy", "finance", "housing", "logistics", "shadow", "crypto"]},
		{"id": "exchange", "of": "exchange", "tabs": ["floor", "companies", "exchanges", "state_shares"]},
		{"id": "tech", "of": "tech", "tabs": ["tech_fields", "tech_breaks", "tech_projects", "tech_races", "tech_ranking"]},
	]},
	{"id": "society", "sign": "people", "areas": [
		{"id": "folk", "of": "society", "tabs": ["population", "opinion", "groups", "generations", "faith"]},
		{"id": "care", "of": "society", "tabs": ["hospitals", "health", "services", "justice"]},
		{"id": "hazards", "of": "climate", "tabs": ["disasters", "forecast", "preparedness", "world_disasters"]},
	]},
	{"id": "world", "sign": "globe", "areas": [
		{"id": "foreign", "of": "foreign", "tabs": ["relations", "offers", "treaties", "blocs", "borders", "crossings", "orgs"]},
		{"id": "intel", "of": "intel", "tabs": ["agencies", "information", "operations", "new_operation", "findings"]},
	]},
	{"id": "force", "sign": "shield", "areas": [
		{"id": "forces", "of": "military", "tabs": ["forces", "military_units", "military_air", "military_navy", "military_nuclear"]},
		{"id": "wars", "of": "military", "tabs": ["wars", "conflicts", "military_fronts", "military_battles", "military_strikes", "military_occupation"]},
	]},
	{"id": "record", "sign": "paper", "areas": [
		{"id": "press", "of": "press", "tabs": []},
		{"id": "chronicle", "of": "chronicle", "tabs": ["events", "history"]},
		{"id": "interest", "of": "interest", "tabs": ["fortune", "private_offers", "private_deals", "exposure", "purchases"]},
	]},
]

const SOURCES := {
	"overview": "society.overview", "population": "society.population", "hospitals": "society.hospitals", "health": "society.health", "prisons": "society.prisons", "faith": "society.faith",
	"disasters": "climate.disasters", "prepared": "climate.preparedness",
	"tenure": "politics.tenure", "government": "politics.government", "pillars": "politics.pillars", "assessment": "politics.assessment", "delivery": "politics.rollouts", "bodies": "state.bodies",
	"parliament": "politics.parliament", "bills": "politics.bills", "laws": "politics.laws", "elections": "politics.elections", "powers": "politics.powers", "inbox": "cabinet.inbox",
}

const HEADLINES := {
	"society/population": "population", "society/opinion": "overview", "society/groups": "overview", "society/faith": "faith", "society/health": "health", "society/hospitals": "hospitals", "society/justice": "prisons",
	"climate/disasters": "disasters", "climate/preparedness": "prepared",
	"cabinet/government": "government", "cabinet/majority": "tenure", "cabinet/matters": "inbox", "cabinet/delivery": "delivery", "cabinet/offices": "bodies", "cabinet/pillars": "pillars", "cabinet/pledges": "government", "cabinet/assessment": "assessment",
	"law/parliament": "parliament", "law/parties": "parliament", "law/bills": "bills", "law/laws": "laws", "law/elections": "elections",
	"powers/president": "powers", "powers/upper": "powers", "powers/court": "powers",
}

static func domain(id: String) -> Dictionary:
	for d: Dictionary in DOMAINS:
		if d.id == id:
			return d
	return {}

static func find(panel: String, tab := "") -> Array:
	var spare := []
	for d: Dictionary in DOMAINS:
		for a: Dictionary in d.areas:
			if a.of != panel:
				continue
			if tab in a.tabs:
				return [d, a, tab]
			if spare.is_empty():
				spare = [d, a, tab if tab != "" or a.tabs.is_empty() else a.tabs[0]]
	return spare

static func ink(id: String) -> Color:
	return Color(Looks.INKS.get(id, Looks.INKS.record))

static func open_tabs(panel: String) -> Array:
	var path := "res://ui/panels/%s.gd" % panel
	if not ResourceLoader.exists(path):
		return []
	var p: PanelBase = load(path).new()
	var out := p.tabs()
	p.free()
	return out

static func headline(key: String, d: Variant) -> Array:
	if d == null:
		return []
	match key:
		"society/population": return [Kit.t("shell.million", {"n": I18n.num(float(d.total) / 1000.0, 1)}), float(d.total), 0, "population", 0.05]
		"society/opinion": return [I18n.percent(d.mood, 0), float(d.mood), 1, "mood", 0.005]
		"society/groups":
			var least: float = d.groups.map(func(g: Dictionary) -> float: return float(g.approval)).min()
			return [I18n.percent(least, 0), least, 1, "approval", 0.005]
		"society/faith": return [I18n.percent(d.practice, 0), float(d.practice), 0, "", 0.005]
		"society/health": return [I18n.num(float(d.body.life), 1), float(d.body.life), 1, "life_expectancy", 0.005] if d.body != null else []
		"society/hospitals": return [Kit.t("ui.hospitals.weeks", {"n": I18n.num(float(d.wait), 1)}), float(d.wait), -1, "hospital_wait", 0.02]
		"society/justice": return [I18n.percent(d.crowding, 0), float(d.crowding), -1, "", 0.005]
		"climate/disasters": return [I18n.num(float(d.count.active)), float(d.count.active), -1, ""]
		"climate/preparedness":
			var level := 0.0
			for k in d.kinds:
				level += float(k.level) / d.kinds.size()
			return [I18n.percent(level, 0), level, 1, "", 0.005]
		"cabinet/government": return [I18n.percent(d.stability, 0), float(d.stability), 1, "stability", 0.005]
		"cabinet/majority": return ["%d / %d" % [int(d.seats), int(d.seats_total)], float(d.seats), 1, "coalition"]
		"cabinet/matters": return [str(d.calls.size()), float(d.calls.size()), 0, ""]
		"cabinet/delivery": return [I18n.percent(d.capacity, 0), float(d.capacity), 1, "", 0.005]
		"cabinet/offices": return [I18n.percent(d.clean, 0), float(d.clean), 1, "", 0.005]
		"cabinet/pillars": return [I18n.percent(d.coup_risk, 1), float(d.coup_risk), -1, ""]
		"cabinet/pledges": return [str(d.pledges.size()), float(d.pledges.size()), 0, "pledge"]
		"cabinet/assessment": return [I18n.num(float(d.score)), float(d.score), 1, "", 0.05]
		"law/parliament": return [str(int(d.majority)), float(d.majority), 0, "majority"]
		"law/parties": return [str(d.parties.size()), float(d.parties.size()), 0, ""]
		"law/bills", "law/laws": return [str(d.size()), float(d.size()), 0, ""]
		"law/elections": return [Kit.t("shell.months", {"n": int(d.next) - Game.date()}), 0.0, 0, ""] if d.next != null else []
		"powers/president": return [I18n.num(float(d.president.trust) * 100.0), float(d.president.trust), 1, ""] if d.president != null else []
		"powers/upper": return [I18n.percent(d.house.coalition, 0), float(d.house.coalition), 1, "", 0.005] if d.house != null else []
		"powers/court": return [I18n.percent(d.court.authority, 0), float(d.court.authority), 1, "", 0.005] if d.court != null else []
	return []
