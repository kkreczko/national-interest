class_name Pages
extends RefCounted

static func fill(p: PanelBase, tab: String) -> bool:
	match "%s/%s" % [str(p.get_script().resource_path).get_file().get_basename(), tab]:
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
		"economy/market":
			if p.args.has("good"):
				await MarketPage.good(p)
			else:
				await MarketPage.goods(p)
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
		"foreign/treaties": await ForeignPage.treaties(p)
		"foreign/blocs": await ForeignPage.blocs(p)
		"foreign/borders": await BorderPage.world(p)
		"foreign/crossings": await BorderPage.crossings(p)
		"foreign/orgs": await OrgsPage.fill(p)
		"intel/agencies": await IntelPage.services(p)
		"intel/information": await IntelPage.information(p)
		"intel/operations": await IntelPage.operations(p)
		"intel/new_operation": IntelPage.start(p)
		"intel/findings": await IntelPage.findings(p)
		_: return false
	return true
