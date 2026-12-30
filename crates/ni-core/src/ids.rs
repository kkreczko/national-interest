use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::{fmt, str::FromStr};

macro_rules! id {
    ($n:ident, $t:ty) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $n(pub $t);
        impl $n {
            #[inline]
            pub fn i(self) -> usize { self.0 as usize }
        }
    };
}
id!(CountryId, u16);
id!(RegionId, u16);
id!(GoodId, u16);
id!(IndustryId, u16);
id!(PolicyId, u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PersonId(pub u32);
impl PersonId {
    pub const NOBODY: PersonId = PersonId(u32::MAX);
    #[inline]
    pub fn i(self) -> usize { self.0 as usize }
}
impl Default for PersonId { fn default() -> Self { PersonId::NOBODY } }

id!(CauseId, u32);
id!(GangId, u16);
id!(OpId, u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FirmId(pub u32);
impl FirmId {
    pub fn new(c: CountryId, idx: usize) -> Self { FirmId(((c.0 as u32) << 16) | idx as u32) }
    pub fn country(self) -> CountryId { CountryId((self.0 >> 16) as u16) }
    pub fn idx(self) -> usize { (self.0 & 0xffff) as usize }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityRef {
    Country(CountryId),
    Region(RegionId),
    Firm(FirmId),
    Person(PersonId),
    Party(CountryId, u8),
    Media(CountryId, u8),
    Agency(CountryId, u8),
    Group(CountryId, u8),
    Industry(CountryId, IndustryId),
    Gang(GangId),
}
impl fmt::Display for EntityRef {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use EntityRef::*;
        match self {
            Country(c) => write!(f, "country:{}", c.0),
            Region(r) => write!(f, "region:{}", r.0),
            Firm(x) => write!(f, "firm:{}", x.0),
            Person(p) => write!(f, "person:{}", p.0),
            Party(c, i) => write!(f, "party:{}:{i}", c.0),
            Media(c, i) => write!(f, "media:{}:{i}", c.0),
            Agency(c, i) => write!(f, "agency:{}:{i}", c.0),
            Group(c, i) => write!(f, "group:{}:{i}", c.0),
            Industry(c, i) => write!(f, "industry:{}:{}", c.0, i.0),
            Gang(g) => write!(f, "gang:{}", g.0),
        }
    }
}
impl FromStr for EntityRef {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || format!("invalid entity: {s}");
        let mut it = s.split(':');
        let kind = it.next().ok_or_else(bad)?;
        let a: u32 = it.next().and_then(|x| x.parse().ok()).ok_or_else(bad)?;
        let b: Option<u32> = it.next().map(|x| x.parse().map_err(|_| bad())).transpose()?;
        let c = || u16::try_from(a).map(CountryId).map_err(|_| bad());
        let sub = || b.and_then(|x| u8::try_from(x).ok()).ok_or_else(bad);
        Ok(match kind {
            "country" => EntityRef::Country(c()?),
            "region" => EntityRef::Region(RegionId(u16::try_from(a).map_err(|_| bad())?)),
            "firm" => EntityRef::Firm(FirmId(a)),
            "person" => EntityRef::Person(PersonId(a)),
            "party" => EntityRef::Party(c()?, sub()?),
            "media" => EntityRef::Media(c()?, sub()?),
            "agency" => EntityRef::Agency(c()?, sub()?),
            "group" => EntityRef::Group(c()?, sub()?),
            "industry" => EntityRef::Industry(c()?, IndustryId(b.and_then(|x| u16::try_from(x).ok()).ok_or_else(bad)?)),
            "gang" => EntityRef::Gang(GangId(u16::try_from(a).map_err(|_| bad())?)),
            _ => return Err(bad()),
        })
    }
}
impl Serialize for EntityRef {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.collect_str(self) }
}
impl<'de> Deserialize<'de> for EntityRef {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(D::Error::custom)
    }
}
