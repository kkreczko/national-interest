class_name Book
extends RefCounted

const DOMAINS := [
	{"id": "decide", "sign": "stamp", "areas": [
		{"id": "decide", "of": "decisions", "tabs": ["decide_now", "decide_state", "decide_law", "decide_money", "decide_economy", "decide_society", "decide_world", "decide_force", "decide_private"]},
		{"id": "command", "of": "cabinet", "tabs": ["matters", "reins"]},
	]},
	{"id": "state", "sign": "state", "areas": [
		{"id": "government", "of": "cabinet", "tabs": ["government", "majority", "talks", "mandate", "pledges", "speech"]},
		{"id": "aims", "of": "guide", "tabs": ["goals"]},
		{"id": "machine", "of": "cabinet", "tabs": ["delivery", "offices", "pillars", "succession", "assessment", "report"]},
		{"id": "powers", "of": "powers", "tabs": ["president", "upper", "committees", "court", "regions"]},
	]},
	{"id": "law", "sign": "ballot", "areas": [
		{"id": "chamber", "of": "law", "tabs": ["parliament", "parties"]},
		{"id": "law", "of": "law", "tabs": ["new_law", "bills", "laws", "policies"]},
		{"id": "vote", "of": "law", "tabs": ["elections", "programme", "trail", "sway", "night"]},
	]},
	{"id": "money", "sign": "coins", "areas": [
		{"id": "budget", "of": "budget", "tabs": ["revenue", "taxes", "spending", "build"]},
		{"id": "coin", "of": "budget", "tabs": ["bank", "currency"]},
		{"id": "debt", "of": "economy", "tabs": ["finance", "crypto"]},
		{"id": "exchange", "of": "exchange", "tabs": ["floor", "companies", "exchanges", "state_shares"]},
	]},
	{"id": "economy", "sign": "factory", "areas": [
		{"id": "economy", "of": "economy", "tabs": ["overview", "market", "industry", "firms", "trade", "shadow"]},
		{"id": "goods", "of": "economy", "tabs": ["goods", "goods_chain"]},
		{"id": "supply", "of": "economy", "tabs": ["energy", "logistics", "housing"]},
		{"id": "tech", "of": "tech", "tabs": ["tech_fields", "tech_breaks", "tech_projects", "tech_races", "tech_ranking"]},
	]},
	{"id": "society", "sign": "people", "areas": [
		{"id": "folk", "of": "society", "tabs": ["population", "opinion", "groups", "generations", "faith"]},
		{"id": "people", "of": "people", "tabs": ["list", "conversations", "media"]},
		{"id": "care", "of": "society", "tabs": ["hospitals", "health", "services", "justice"]},
		{"id": "hazards", "of": "climate", "tabs": ["disasters", "forecast", "preparedness", "world_disasters"]},
	]},
	{"id": "world", "sign": "globe", "areas": [
		{"id": "foreign", "of": "foreign", "tabs": ["relations", "offers", "treaties", "deals", "blocs", "orgs"]},
		{"id": "land", "of": "foreign", "tabs": ["borders", "crossings"]},
		{"id": "intel", "of": "intel", "tabs": ["agencies", "new_operation", "operations", "findings", "files", "sharing", "defence", "warnings", "web", "information"]},
	]},
	{"id": "force", "sign": "shield", "areas": [
		{"id": "forces", "of": "military", "tabs": ["forces", "military_units", "military_air", "military_navy", "military_nuclear"]},
		{"id": "wars", "of": "military", "tabs": ["wars", "conflicts", "military_fronts", "military_battles", "military_strikes", "military_occupation"]},
	]},
	{"id": "record", "sign": "paper", "areas": [
		{"id": "guide", "of": "guide", "tabs": ["briefing", "turn", "tasks", "compendium"]},
		{"id": "ask", "of": "cabinet", "tabs": ["ask"]},
		{"id": "press", "of": "press", "tabs": []},
		{"id": "chronicle", "of": "chronicle", "tabs": ["events", "yearbook", "years", "places", "record"]},
		{"id": "charts", "of": "chronicle", "tabs": ["history", "why", "chain", "after", "beside", "ties"]},
	]},
	{"id": "private", "sign": "case", "areas": [
		{"id": "interest", "of": "interest", "tabs": ["fortune", "private_offers", "private_deals", "purchases", "exposure"]},
	]},
]
const INKS := {"decide": "state", "law": "state", "money": "economy", "private": "record"}

const SOURCES := {
	"overview": "society.overview", "population": "society.population", "hospitals": "society.hospitals", "health": "society.health", "prisons": "society.prisons", "faith": "society.faith",
	"disasters": "climate.disasters", "prepared": "climate.preparedness",
	"tenure": "politics.tenure", "government": "politics.government", "pillars": "politics.pillars", "assessment": "politics.assessment", "delivery": "politics.rollouts", "bodies": "state.bodies",
	"parliament": "politics.parliament", "bills": "politics.bills", "laws": "politics.laws", "elections": "politics.elections", "powers": "politics.powers", "inbox": "cabinet.inbox",
	"budget": "economy.budget", "money": "economy.monetary", "projects": "economy.projects", "economy": "economy.overview", "industries": "economy.industries", "firms": "economy.firms", "trade": "economy.trade", "energy": "economy.energy", "finance": "economy.finance", "housing": "economy.housing", "shadow": "economy.shadow",
	"floor": "market.exchange", "listed": "market.screen", "bourses": "market.world", "tech": "tech.overview", "breaks": "tech.breakthroughs",
	"generations": "society.generations", "country": "world.country", "forecast": "climate.forecast",
	"relations": "nations.relations", "offers": "nations.offers", "treaties": "nations.treaties", "deals": "nations.deals", "warnings": "nations.warnings", "services": "people.services", "stories": "people.narratives", "operations": "people.operations", "findings": "people.findings", "files": "people.files", "sharing": "people.sharing",
	"army": "military.overview", "air": "military.air", "navy": "military.navy", "wars": "nations.wars", "fights": "conflict.world", "battles": "military.battles", "occupied": "military.occupation",
	"persons": "people.list", "talks": "people.conversations", "media": "people.media",
}

static func asked(key: String) -> Dictionary:
	return {"country": Game.me(), "services": false} if key == "firms" else {"country": Game.me()}

const HEADLINES := {
	"society/population": "population", "society/opinion": "overview", "society/groups": "overview", "society/faith": "faith", "society/health": "health", "society/hospitals": "hospitals", "society/justice": "prisons",
	"climate/disasters": "disasters", "climate/preparedness": "prepared",
	"cabinet/government": "government", "cabinet/mandate": "tenure", "cabinet/majority": "tenure", "cabinet/matters": "inbox", "decisions/decide_now": "inbox", "cabinet/delivery": "delivery", "cabinet/offices": "bodies", "cabinet/pillars": "pillars", "cabinet/pledges": "government", "cabinet/assessment": "assessment",
	"law/parliament": "parliament", "law/parties": "parliament", "law/bills": "bills", "law/laws": "laws", "law/elections": "elections",
	"powers/president": "powers", "powers/upper": "powers", "powers/court": "powers",
	"people/list": "persons", "people/conversations": "talks", "people/media": "media",
	"budget/revenue": "budget", "budget/spending": "budget", "budget/bank": "money", "budget/currency": "money", "budget/build": "projects",
	"economy/overview": "economy", "economy/market": "economy", "economy/industry": "industries", "economy/firms": "firms", "economy/trade": "trade", "economy/energy": "energy", "economy/finance": "finance", "economy/housing": "housing", "economy/shadow": "shadow",
	"exchange/floor": "floor", "exchange/companies": "listed", "exchange/exchanges": "bourses", "tech/tech_fields": "tech", "tech/tech_ranking": "tech", "tech/tech_breaks": "breaks",
	"society/generations": "generations", "society/services": "country", "climate/forecast": "forecast",
	"foreign/relations": "relations", "foreign/offers": "offers", "foreign/treaties": "treaties", "foreign/deals": "deals", "foreign/blocs": "country",
	"intel/agencies": "services", "intel/information": "stories", "intel/operations": "operations", "intel/findings": "findings", "intel/files": "files", "intel/sharing": "sharing", "intel/warnings": "warnings",
	"military/forces": "army", "military/military_units": "army", "military/military_air": "air", "military/military_navy": "navy", "military/wars": "wars", "military/conflicts": "fights", "military/military_battles": "battles", "military/military_occupation": "occupied",
}

static func domain(id: String) -> Dictionary:
	for d: Dictionary in DOMAINS:
		if d.id == id:
			return d
	return {}

static func place(page: String, whole := true) -> String:
	var at := find(page.get_slice("/", 0), page.get_slice("/", 1) if page.contains("/") else "")
	if at.is_empty():
		return Kit.t("panel." + page.get_slice("/", 0)) if I18n.has("panel." + page.get_slice("/", 0)) else ""
	return " → ".join([Kit.t("shell.domain." + at[0].id), Kit.t("shell.area." + at[1].id)] + ([Kit.t("tab." + at[2])] if whole and at[2] != "" else []))

static func find(panel: String, tab := "") -> Array:
	var spare := []
	if tab == "":
		var open := open_tabs(panel)
		tab = open[0] if not open.is_empty() else ""
	for d: Dictionary in DOMAINS:
		for a: Dictionary in d.areas:
			if a.of != panel:
				continue
			if tab in a.tabs:
				return [d, a, tab]
			if spare.is_empty():
				spare = [d, a, tab if tab != "" or a.tabs.is_empty() else a.tabs[0]]
	return spare

const DECIDED := {
	"goods": ["economy/market", "economy/trade"],
	"command": ["decisions/decide_now"], "government": ["cabinet/delivery", "law/new_law"], "machine": ["cabinet/government", "law/new_law"], "powers": ["cabinet/majority", "law/new_law"],
	"chamber": ["law/new_law", "cabinet/majority"], "law": ["law/new_law", "cabinet/majority"], "vote": ["law/trail", "law/programme"],
	"budget": ["budget/taxes", "budget/spending"], "coin": ["budget/bank", "budget/taxes"], "debt": ["budget/bank", "budget/taxes"], "exchange": ["exchange/state_shares", "budget/bank"],
	"economy": ["budget/taxes", "law/new_law"], "supply": ["budget/build", "law/new_law"], "tech": ["tech/tech_projects", "budget/spending"],
	"folk": ["law/new_law", "budget/spending"], "people": ["cabinet/government", "intel/new_operation"], "care": ["budget/spending", "law/new_law"], "hazards": ["climate/preparedness", "climate/disasters"],
	"foreign": ["foreign/relations", "foreign/offers"], "land": ["foreign/relations", "foreign/offers"], "intel": ["intel/new_operation", "intel/agencies"], "forces": ["military/forces", "budget/spending"], "wars": ["military/wars", "foreign/relations"],
	"guide": ["decisions/decide_now", "law/new_law"], "ask": ["decisions/decide_now", "law/new_law"], "chronicle": ["decisions/decide_now", "law/new_law"], "charts": ["decisions/decide_now", "law/new_law"], "interest": ["interest/private_offers", "interest/purchases"],
}

static func decided(key: String) -> Array:
	var at := find(key.get_slice("/", 0), key.get_slice("/", 1))
	return DECIDED.get(at[1].id if not at.is_empty() else "foreign", []).filter(func(to: String) -> bool: return to != key)

static func ink(id: String) -> Color:
	return Color(Looks.INKS.get(INKS.get(id, id), Looks.INKS.record))

static func open_tabs(panel: String) -> Array:
	var path := "res://ui/panels/%s.gd" % panel
	if not ResourceLoader.exists(path):
		return []
	var p: PanelBase = load(path).new()
	var out := p.tabs()
	p.free()
	return out

const TOPICS := {"society/faith": "", "cabinet/pillars": "coup_risk"}

const BASIS := {
	"cabinet/ask": "approval", "law/bills": "majority", "law/new_law": "law", "law/programme": "pledge", "powers/regions": "autonomy", "people/conversations": "influence",
	"country/events_here": "gdp", "country/diplomacy": "gdp", "foreign/offers": "offer", "foreign/deals": "free_trade", "intel/operations": "covert", "intel/new_operation": "covert", "intel/defence": "covert", "intel/warnings": "covert", "intel/web": "covert", "intel/files": "covert", "intel/sharing": "covert", "interest/private_deals": "purse", "interest/private_offers": "purse",
}

static func basis(key: String) -> String:
	return str(BASIS.get(key, "stability"))

static func topic(key: String) -> String:
	return str(TOPICS.get(key, _topics.get(key, "")))

static var _topics := {}

static func headline(key: String, d: Variant) -> Array:
	var h := _headline(key, d)
	if h.size() > 3 and h[3] != "":
		_topics[key] = h[3]
	return h

static func _sum(d: Dictionary, what: String) -> float:
	return d.values().reduce(func(n: float, x: Variant) -> float: return n + float(x[what] if what != "" else x), 0.0)

static func _headline(key: String, d: Variant) -> Array:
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
		"cabinet/majority", "cabinet/mandate": return ["%d / %d" % [int(d.seats), int(d.seats_total)], float(d.seats), 1, "coalition"]
		"cabinet/matters", "decisions/decide_now": return [str(d.calls.size()), float(d.calls.size()), 0, ""]
		"cabinet/delivery": return [I18n.percent(d.capacity, 0), float(d.capacity), 1, "", 0.005]
		"cabinet/offices": return [I18n.percent(1.0 - float(d.clean), 0), 1.0 - float(d.clean), -1, "", 0.005]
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
		"people/list": return [I18n.num(float(d.total)), float(d.total), 0, ""]
		"people/conversations", "people/media", "foreign/offers", "foreign/treaties", "intel/findings", "military/military_battles", "military/military_occupation": return [str(d.size()), float(d.size()), 0, ""]
		"intel/operations":
			var live: int = d.filter(func(o: Dictionary) -> bool: return IntelPage.live(o)).size()
			return [str(live), float(live), 0, ""]
		"budget/revenue": return [I18n.percent(d.revenue_total / d.gdp, 0), float(d.revenue_total / d.gdp), 0, "", 0.005]
		"budget/spending": return [I18n.percent(d.spending_total / d.gdp, 0), float(d.spending_total / d.gdp), 0, "", 0.005]
		"budget/bank": return [I18n.percent(d.bank.policy_rate), float(d.bank.policy_rate), 0, "policy_rate"]
		"budget/currency": return [I18n.num(float(d.currency.per_usd), 2), float(d.currency.per_usd), 0, "", 0.005] if d.currency != null else []
		"budget/build": return [str(d.active.size()), float(d.active.size()), 0, ""]
		"economy/overview": return [Kit.signed(d.growth) + "%", float(d.growth), 1, "growth"]
		"economy/market": return [I18n.percent(d.inflation), float(d.inflation), -1, "inflation"]
		"economy/industry":
			var made := 0.0
			var used := 0.0
			for i in d.industries:
				made += float(i.output)
				used += float(i.output) * float(i.load)
			return [I18n.percent(used / maxf(made, 1e-9), 0), used / maxf(made, 1e-9), 1, "", 0.005]
		"economy/firms": return [I18n.num(float(d.total)), float(d.total), 0, ""]
		"economy/trade": return [Kit.signed(d.exports_gdp - d.imports_gdp) + "%", float(d.exports_gdp - d.imports_gdp), 1, ""]
		"economy/energy": return [I18n.percent(d.security, 0), float(d.security), 1, "", 0.005]
		"economy/finance": return [I18n.percent(d.bonds.yield), float(d.bonds.yield), -1, ""]
		"economy/housing": return [Kit.signed(SupplyPage.home_year(d)) + "%", SupplyPage.home_year(d), 0, ""]
		"economy/shadow": return [I18n.percent(d.share, 0), float(d.share), -1, "", 0.005]
		"exchange/floor": return [I18n.num(float(d.index), 1), float(d.index), 1, "", 0.05] if d.open else []
		"exchange/companies": return [I18n.num(float(d.total)), float(d.total), 0, ""]
		"exchange/exchanges": return [I18n.num(float(d.index), 1), float(d.index), 0, "", 0.05]
		"tech/tech_fields": return [I18n.num(float(d.score), 1), float(d.score), 1, "", 0.05]
		"tech/tech_ranking": return [Kit.t("shell.place", {"n": int(d.rank)}), float(d.rank), -1, ""]
		"tech/tech_breaks":
			var made: int = d.list.filter(func(x: Dictionary) -> bool: return x.stage == "done").size()
			return [str(made), float(made), 1, ""]
		"society/generations":
			var most: float = d.cohorts.map(func(x: Dictionary) -> float: return float(x.weight)).max() if not d.cohorts.is_empty() else 0.0
			return [I18n.percent(most, 0), most, 0, "", 0.005] if most > 0.0 else []
		"society/services": return [I18n.percent(d.society.education, 0), float(d.society.education), 1, "education", 0.005]
		"climate/forecast": return [str(d.warnings.size()), float(d.warnings.size()), -1, ""]
		"foreign/relations":
			var friends: int = d.filter(func(x: Dictionary) -> bool: return x.allied).size()
			return [str(friends), float(friends), 1, ""]
		"foreign/deals": return [str(d.talks.size()), float(d.talks.size()), 0, ""]
		"foreign/blocs": return [str(d.blocs.size()), float(d.blocs.size()), 0, ""]
		"intel/files":
			var heavy: int = d.filter(func(x: Dictionary) -> bool: return float(x.strength) > 0.0).size()
			return [str(heavy), float(heavy), 0, ""]
		"intel/sharing":
			var with: int = d.partners.filter(func(x: Dictionary) -> bool: return x.scope != null).size()
			return [str(with), float(with), 1, ""]
		"intel/defence": return [str(d.cases.size()), float(d.cases.size()), 0, ""]
		"intel/warnings":
			var raised: int = d.list.filter(func(x: Dictionary) -> bool: return int(x.band) > 0).size()
			return [str(raised), float(raised), 0, ""]
		"intel/agencies": return [I18n.percent(d.foreign, 0), float(d.foreign), 1, "", 0.005]
		"intel/information": return [str(d.stories.size()), float(d.stories.size()), 0, ""]
		"military/forces": return [Poster.short(float(d.personnel) / 1000.0), float(d.personnel), 0, "", 500.0]
		"military/military_units": return [I18n.num(float(d.units)), float(d.units), 0, ""]
		"military/military_air":
			var planes := _sum(d.total, "planes")
			return [I18n.num(planes), planes, 0, "", 0.5]
		"military/military_navy":
			var ships := _sum(d.total, "")
			return [I18n.num(ships), ships, 0, "", 0.5]
		"military/wars":
			var on: int = d.filter(func(x: Dictionary) -> bool: return x.until == null).size()
			return [str(on), float(on), -1, ""]
		"military/conflicts":
			var on: int = d.movements.filter(func(x: Dictionary) -> bool: return x.phase in ["insurgency", "war", "frozen"]).size()
			return [str(on), float(on), -1, ""]
	return []
