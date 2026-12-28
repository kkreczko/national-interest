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
		_: return false
	return true
