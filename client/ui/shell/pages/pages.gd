class_name Pages
extends RefCounted

const VIEWS := {
	"chronicle/history": ["office_page", ["_figure"]], "chronicle/after": ["office_page", ["_law", "_other"]], "chronicle/beside": ["beside_page", ["_figure", "_group"]],
	"chronicle/places": ["places_page", ["_figure"]], "chronicle/yearbook": ["yearbook_page", ["_year"]], "chronicle/ties": ["ties_page", ["_across", "_up"]],
	"chronicle/why": ["why_page", ["_figure", "_side", "_months", "_path", "_subject"]], "chronicle/chain": ["chain_page", ["_figure", "_side", "_months", "_depth", "_subject"]],
	"chronicle/years": ["years_page", ["_first", "_second", "_lag"]],
}
static var _lent := {}

static func key(p: PanelBase, tab: String) -> String:
	return "%s/%s" % [str(p.get_script().resource_path).get_file().get_basename(), tab]

static func _keeper(at: String) -> GDScript:
	return load("res://ui/shell/pages/%s.gd" % VIEWS[at][0])

static func view(p: PanelBase) -> Dictionary:
	var at := key(p, p.tab)
	var out := {}
	if VIEWS.has(at):
		for k: String in VIEWS[at][1]:
			out[k] = _keeper(at).get(k)
	return out

static func show(at: String, seen: Dictionary) -> void:
	if VIEWS.has(at):
		for k: String in VIEWS[at][1]:
			if seen.has(k):
				_keeper(at).set(k, type_convert(seen[k], typeof(_keeper(at).get(k))))

static func _give_back(who: String) -> void:
	var x: Dictionary = _lent[who]
	_lent.erase(who)
	for k: String in x.before:
		if x.keeper.get(k) == x.during[k]:
			x.keeper.set(k, x.before[k])

static func fill(p: PanelBase, tab: String) -> bool:
	var at := key(p, tab)
	if not VIEWS.has(at):
		return await _fill(p, at, tab)
	var who: String = VIEWS[at][0]
	var mine := p.get_instance_id()
	while _lent.has(who):
		await (Engine.get_main_loop() as SceneTree).process_frame
		if _lent.has(who) and not is_instance_id_valid(_lent[who].by):
			_give_back(who)
	if not is_instance_id_valid(mine):
		return true
	var keeper := _keeper(at)
	var x := {"by": mine, "keeper": keeper, "before": {}, "during": {}}
	_lent[who] = x
	if p.has_meta("view"):
		for k: String in VIEWS[at][1]:
			x.before[k] = keeper.get(k)
		show(at, p.get_meta("view"))
		for k: String in x.before:
			x.during[k] = keeper.get(k)
	await _fill(p, at, tab)
	if _lent.get(who) == x:
		_give_back(who)
	return true

static func _fill(p: PanelBase, at: String, tab: String) -> bool:
	match at:
		"society/population": await PopulationPage.fill(p)
		"society/hospitals": await HospitalsPage.fill(p)
		"society/opinion": await OpinionPage.fill(p)
		"society/groups": await GroupsPage.fill(p)
		"society/generations": await GenerationsPage.fill(p)
		"society/faith": await FaithPage.fill(p)
		"society/health": await HealthPage.fill(p)
		"society/services": await ServicesPage.fill(p)
		"society/justice": await JusticePage.fill(p)
		"climate/disasters": await HazardsPage.fill(p, Game.me())
		"climate/world_disasters": await HazardsPage.fill(p, -1)
		"climate/forecast": await HazardsPage.forecast(p)
		"climate/preparedness": await HazardsPage.preparedness(p)
		"cabinet/majority": await MajorityPage.fill(p)
		"cabinet/talks": await TalksPage.fill(p)
		"cabinet/mandate": await MandatePage.fill(p)
		"cabinet/government": await CabinetPage.fill(p)
		"cabinet/matters": await MattersPage.fill(p)
		"cabinet/reins": await ReinsPage.fill(p)
		"cabinet/report": await ReinsPage.report(p)
		"cabinet/delivery": await WorksPage.delivery(p)
		"cabinet/offices": await WorksPage.bodies(p)
		"cabinet/succession": await OrderPage.succession(p)
		"cabinet/pillars": await OrderPage.pillars(p)
		"cabinet/pledges": await OrderPage.pledges(p)
		"cabinet/assessment": await OrderPage.assessment(p)
		"law/parliament": await AssemblyPage.parliament(p)
		"law/parties": await AssemblyPage.parties(p)
		"law/elections": await AssemblyPage.elections(p)
		"law/trail": await TrailPage.fill(p)
		"law/night": await NightPage.fill(p)
		"law/sway": await SwayPage.fill(p)
		"law/new_law": DraftPage.fill(p)
		"law/bills": await StatutePage.bills(p)
		"law/laws": await StatutePage.laws(p)
		"law/policies": await StatutePage.policies(p)
		"powers/president", "powers/upper", "powers/court", "powers/regions", "powers/committees": await BalancePage.fill(p, tab)
		"people/list": await PersonsPage.list(p)
		"people/card": await PersonsPage.card(p)
		"people/conversations": await PersonsPage.conversations(p)
		"people/network": await CounselPage.ties(p)
		"people/media": await PersonsPage.media(p)
		"budget/revenue": await BudgetPage.flow(p)
		"budget/taxes": await BudgetPage.hundred(p, "revenue")
		"budget/spending": await BudgetPage.hundred(p, "spending")
		"budget/build": await BudgetPage.build(p)
		"budget/bank": await BankPage.rate(p)
		"budget/currency": await BankPage.currency(p)
		"economy/overview": await MarketPage.overview(p)
		"economy/goods", "economy/market":
			if p.args.has("good"):
				await GoodsPage.good(p)
			elif p.tab == "goods":
				await GoodsPage.list(p)
			else:
				await MarketPage.goods(p)
		"economy/goods_chain": await LinksPage.fill(p)
		"economy/industry":
			if p.args.has("industry"):
				await IndustryPage.one(p)
			else:
				await IndustryPage.list(p)
		"economy/firms":
			if p.args.has("firm"):
				await IndustryPage.firm(p)
			else:
				await IndustryPage.firms(p)
		"economy/trade": await MarketPage.trade(p)
		"economy/energy": await SupplyPage.energy(p)
		"economy/finance": await SupplyPage.finance(p)
		"economy/housing": await SupplyPage.housing(p)
		"economy/logistics": await SupplyPage.regions(p)
		"economy/shadow": await SupplyPage.shadow(p)
		"economy/crypto": await SupplyPage.crypto(p)
		"exchange/floor": await ExchangePage.floor(p)
		"exchange/companies":
			if p.args.has("firm"):
				await ExchangePage.company(p)
			else:
				await ExchangePage.companies(p)
		"exchange/exchanges": await ExchangePage.world(p)
		"exchange/state_shares": await ExchangePage.state(p)
		"tech/tech_fields": await TechPage.fields(p)
		"tech/tech_breaks": await TechPage.breaks(p)
		"tech/tech_projects": await TechPage.projects(p)
		"tech/tech_races": await TechPage.races(p)
		"tech/tech_ranking": await TechPage.ranking(p)
		"foreign/relations": await ForeignPage.relations(p)
		"foreign/offers": await ForeignPage.offers(p)
		"foreign/deals": await DealsPage.fill(p)
		"foreign/treaties": await ForeignPage.treaties(p)
		"foreign/blocs": await ForeignPage.blocs(p)
		"foreign/borders": await BorderPage.world(p)
		"foreign/crossings": await BorderPage.crossings(p)
		"foreign/orgs": await OrgsPage.fill(p)
		"intel/agencies": await IntelPage.services(p)
		"intel/information": await IntelPage.information(p)
		"intel/operations": await IntelPage.operations(p)
		"intel/web": await LeaksPage.web(p)
		"intel/new_operation": IntelPage.start(p)
		"intel/findings": await IntelPage.findings(p)
		"intel/files": await FilesPage.fill(p)
		"intel/sharing": await SharingPage.fill(p)
		"intel/defence": await DefencePage.fill(p)
		"intel/warnings": await WarningsPage.fill(p)
		"military/forces": await ForcePage.forces(p)
		"military/military_units": await ForcePage.units(p)
		"military/military_air": await ForcePage.air(p)
		"military/military_navy": await ForcePage.navy(p)
		"military/military_nuclear": await ForcePage.nuclear(p)
		"military/wars": await WarPage.wars(p)
		"military/conflicts": await WarPage.conflicts(p)
		"military/military_fronts": await WarPage.fronts(p)
		"military/military_battles": await WarPage.battles(p)
		"military/military_strikes": await WarPage.strikes(p)
		"military/military_occupation": await WarPage.occupation(p)
		"country/overview": await PlacePage.country(p)
		"country/diplomacy": PlacePage.deeds(p)
		"country/events_here": await PlacePage.events(p)
		"country/ai": await PlacePage.plans(p)
		"guide/briefing": await BriefingPage.fill(p)
		"guide/goals": await GoalsPage.fill(p)
		"guide/turn": await TurnPage.fill(p)
		"guide/tasks": await TasksPage.fill(p)
		"guide/compendium": await CompendiumPage.fill(p)
		"chronicle/after": await OfficePage.after(p)
		"chronicle/why": await WhyPage.fill(p)
		"chronicle/chain": await ChainPage.fill(p)
		"chronicle/yearbook": await YearbookPage.fill(p)
		"chronicle/beside": await BesidePage.fill(p)
		"chronicle/ties": await TiesPage.fill(p)
		"chronicle/years": await YearsPage.fill(p)
		"chronicle/places": await PlacesPage.fill(p)
		"region/": await PlacePage.region(p)
		"chronicle/events": await RecordPage.events(p)
		"chronicle/history": await RecordPage.history(p)
		"interest/fortune": await PursePage.fortune(p)
		"interest/private_offers": await PursePage.offers(p)
		"interest/private_deals": await PursePage.deals(p)
		"interest/exposure": await PursePage.exposure(p)
		"interest/purchases": await PursePage.purchases(p)
		_: return false
	return true
