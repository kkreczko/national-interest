class_name Outcome
extends RefCounted

const MONEY := ["cost", "monthly", "money", "held", "held_after", "yearly_cost", "unit_price", "income", "private_cost", "files_money"]
const COUNTS := ["months", "weeks_after", "km", "sites", "size", "rebuild_months", "industry_months", "personnel", "recruits_most", "n", "delivery", "time_needed", "rollout_months_before", "rollout_months_after", "rollouts_affected", "hours", "launchers", "planes", "shots", "men", "wave", "guard", "electricity_twh", "warheads_expected", "votes_needed", "members", "reserves_after", "jobs", "files_months", "files_stands_for"]
const SHARES := ["share", "share_before", "share_after", "state_share", "shelter", "audit_quality", "policy_rate", "cover", "trade_regained", "rollout_ceiling", "works", "stopped", "world_output", "credibility", "retaliation", "blocked_share", "border_share", "un_budget_share", "state_able_before", "state_able_after", "state_honest_before", "state_honest_after", "state_pay_after", "poll_yes", "poll_turnout", "files_proof", "files_kept", "files_fair", "files_scandal", "files_fear", "files_pride"]
const PLAIN := ["relations", "gap", "stolen", "votes_yes", "votes_no", "conditions", "their_allies", "monthly_cost", "tranche", "owed", "saved_yearly", "trade_affected", "transit_value", "transit_kt", "fee_revenue", "trade_with_them", "trade_of_others", "guests_from_them", "stamina", "promises", "files_relations"]
const SMALL := 0.002

static func neutral(k: String) -> bool:
	return k != "private_cost" and (k in MONEY or k in COUNTS or k in SHARES or k == "per_usd_after")

static func say(k: String, v: float) -> String:
	if k == "private_cost":
		return ("+" if v > 0.0 else "") + I18n.local(v)
	if k in MONEY:
		return I18n.local(v)
	if k in COUNTS:
		return I18n.num(v, 0 if absf(v - roundf(v)) < 0.05 else 1)
	if k in SHARES:
		return I18n.percent(v, 1)
	if k == "per_usd_after":
		return I18n.num(v, 2)
	if k in PLAIN or absf(v) >= 5.0:
		return Kit.signed(v, false)
	if absf(v) < SMALL:
		return ("+" if v > 0.0 else "") + I18n.num(v * 100.0, 2) + "%"
	return Kit.signed(v) + "%"
