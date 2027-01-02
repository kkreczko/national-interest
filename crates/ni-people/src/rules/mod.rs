mod attitude;
mod info;
mod interest;
mod ops;
mod person;
mod press;
mod talk;
mod vitals;
pub use attitude::*;
pub use info::*;
pub use interest::*;
pub use ops::*;
pub use person::*;
pub use press::*;
pub use talk::*;
pub use vitals::*;
use ni_core::prelude::*;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Rules {
    pub make: MakeRules,
    pub seats: SeatsRules,
    pub territory: TerritoryRules,
    pub ops: OpsRules,
    pub intel: IntelRules,
    pub leak: LeakRules,
    pub ai: AiRules,
    pub attitude: AttitudeRules,
    pub impact: ImpactRules,
    pub react: ReactRules,
    pub talk: TalkRules,
    pub vitals: VitalsRules,
    pub press: PressRules,
    pub query: QueryRules,
    pub card: CardRules,
    pub spread: SpreadRules,
    pub book: BookRules,
    pub polls: PollsRules,
    pub rise: RiseRules,
    pub facts: FactsRules,
    pub moves: MovesRules,
    pub info_act: InfoActRules,
    pub minds: MindsRules,
    pub law: LawRules,
    pub deal: DealRules,
    pub giving: GivingRules,
    pub campaign: CampaignRules,
    pub offer: OfferRules,
    pub circle: CircleRules,
    pub purse: PurseRules,
    pub shop: ShopRules,
    pub case: CaseRules,
    pub interest_view: InterestViewRules,
    pub interest_act: InterestActRules,
    pub forms: Forms,
}

pub fn rules(d: &GameData) -> &'static Rules { d.table(Rules::load) }

fn read<T: DeserializeOwned>(d: &GameData, file: &str) -> T {
    let path = format!("people/rules/{file}.json");
    let mut v = d.extra(&path).unwrap_or_else(|| panic!("missing or broken file data/{path}"));
    if let Some(o) = v.as_object_mut() { o.remove("sources"); }
    serde_json::from_value(v).unwrap_or_else(|e| panic!("data/{path} does not hold every rule: {e}"))
}

fn exact<'a, T>(what: &str, table: &BTreeMap<String, T>, keys: impl IntoIterator<Item = &'a str>) {
    let (have, want): (Vec<&str>, Vec<&str>) = (table.keys().map(String::as_str).collect(), keys.into_iter().collect::<std::collections::BTreeSet<_>>().into_iter().collect());
    assert!(have == want, "data/people/rules: {what} holds {have:?} and the game asks for {want:?}");
}

fn same<'a>(what: &str, have: impl Iterator<Item = &'a str>, want: &[&str]) {
    let have: Vec<&str> = have.collect();
    assert!(have == want, "data/people/rules: {what} holds {have:?} and the game asks for {want:?}");
}

impl Rules {
    pub fn load(d: &GameData) -> Rules {
        let person: PersonFile = read(d, "person");
        let ops: OpsFile = read(d, "ops");
        let attitude: AttitudeFile = read(d, "attitude");
        let talk: TalkFile = read(d, "talk");
        let vitals: VitalsFile = read(d, "vitals");
        let press: PressFile = read(d, "press");
        let info: InfoFile = read(d, "info");
        let interest: InterestFile = read(d, "interest");
        let r = Rules { make: person.make, seats: person.seats, territory: person.territory, ops: ops.ops, intel: ops.intel, leak: ops.leak, ai: ops.ai, attitude: attitude.attitude, impact: attitude.impact, react: attitude.react, talk: talk.talk, vitals: vitals.vitals, press: press.press, query: press.query, card: press.card, spread: info.spread, book: info.book, polls: info.polls, rise: info.rise, facts: info.facts, moves: info.moves, info_act: info.info_act, minds: info.minds, law: interest.law, deal: interest.deal, giving: interest.giving, campaign: interest.campaign, offer: interest.offer, circle: interest.circle, purse: interest.purse, shop: interest.shop, case: interest.case, interest_view: interest.interest_view, interest_act: interest.interest_act, forms: read(d, "forms") };
        r.check();
        r
    }
    fn check(&self) {
        exact("make.traits", &self.make.traits, crate::make::ROLES.map(crate::make::role_id));
        exact("make.views", &self.make.views, crate::make::ROLES.map(crate::make::role_id));
        exact("make.secrets", &self.make.secrets, crate::make::secret_keys());
        exact("make.secret_rates", &self.make.secret_rates, crate::make::secret_keys());
        exact("ops.demand", &self.ops.demand, crate::ops::DEMANDS);
        same("ops.kinds", self.ops.kinds.iter().map(|k| k.id), &crate::ops::KINDS);
        exact("react.rest", &self.react.rest, ["lobby", "finance", "capital", "strike", "expose", "resign", "defect", "conspire", "speak", "support"]);
        exact("talk.cost", &self.talk.cost, crate::talk::DEALS);
        exact("press.moves", &self.press.moves, ["inflation", "unemployment", "growth", "bond_yield", "stock_index", "fx"]);
        exact("ops.harm_shown", &self.ops.harm_shown, ["assassinate", "kidnap", "intimidate", "threaten", "disclose", "blackmail", "bribe"]);
        exact("purse.pay_role", &self.purse.pay_role, crate::make::ROLES.map(crate::make::role_id));
        exact("deal.weight", &self.deal.weight, ["verdict", "secrets", "skim", "contract", "law", "kickback", "vote", "post", "loyalty", "permit", "insider", "campaign", "patronage"]);
        exact("giving.need", &self.giving.need, ["silence", "article", "loyalty"]);
    }
}
