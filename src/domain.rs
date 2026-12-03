use serde::{Deserialize, Deserializer};

/// A rating from 1 to 100. The database enforces the range with a `CHECK` constraint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub struct Score(u8);

impl std::fmt::Display for Score {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl TryFrom<i64> for Score {
    type Error = String;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        u8::try_from(value)
            .ok()
            .filter(|v| (1..=100).contains(v))
            .map(Self)
            .ok_or_else(|| format!("invalid score: {value}"))
    }
}

impl Score {
    pub fn value(self) -> u8 {
        self.0
    }
}

/// A single row in the `lunch` table.
#[derive(Debug)]
pub struct Lunch {
    pub id: i64,
    pub name: String,
    pub ole_magnus: Option<Score>,
    pub mathias: Option<Score>,
    pub sander: Option<Score>,
    pub place: Option<Place>,
    pub date: YearMonthDay,
}

impl Lunch {
    /// The mean of the ratings that were given, or `None` if nobody rated it.
    #[expect(
        clippy::cast_precision_loss,
        reason = "ratings are 1-100, so the sum is exactly representable"
    )]
    pub fn average(&self) -> Option<f32> {
        let ratings: Vec<u32> = [self.ole_magnus, self.mathias, self.sander]
            .into_iter()
            .flatten()
            .map(|score| u32::from(score.value())) // Summing u8 values may overflow, so we cast to u32
            .collect();
        if ratings.is_empty() {
            return None;
        }
        Some(ratings.iter().sum::<u32>() as f32 / ratings.len() as f32)
    }
}

/// A dish on the canteen menu, synced from Izy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dish {
    pub izy_id: i64,
    pub name: String,
    pub place: Option<Place>,
    /// The dish's order within its canteen's menu.
    pub position: i64,
}

/// Places where you can eat lunch
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
pub enum Place {
    HMV13,
    HMV59,
}

impl Place {
    pub const ALL: [Self; 2] = [Self::HMV13, Self::HMV59];

    /// The name used both in the database and in form values.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HMV13 => "HMV 1-3",
            Self::HMV59 => "HMV 5-9",
        }
    }
}

impl std::str::FromStr for Place {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|place| place.as_str() == s)
            .ok_or_else(|| format!("unknown place: {s}"))
    }
}

/// A date in the format `YYYY-MM-DD`.
///
/// We don't really care for the time of day.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct YearMonthDay {
    pub year: u32,
    pub month: u32,
    pub day: u32,
}

impl Default for YearMonthDay {
    fn default() -> Self {
        let now = jiff::Timestamp::now()
            .to_zoned_datetime(jiff::tz::TimeZone::UTC)
            .date();
        Self {
            year: u32::try_from(now.year()).unwrap(),
            month: u32::try_from(now.month()).unwrap(),
            day: u32::try_from(now.day()).unwrap(),
        }
    }
}

impl From<jiff::civil::Date> for YearMonthDay {
    fn from(date: jiff::civil::Date) -> Self {
        Self {
            year: u32::try_from(date.year()).unwrap(),
            month: u32::try_from(date.month()).unwrap(),
            day: u32::try_from(date.day()).unwrap(),
        }
    }
}

impl std::fmt::Display for YearMonthDay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Stored as `TEXT` in the `YYYY-MM-DD` format.
impl sqlx::Type<sqlx::Sqlite> for YearMonthDay {
    fn type_info() -> sqlx::sqlite::SqliteTypeInfo {
        <String as sqlx::Type<sqlx::Sqlite>>::type_info()
    }
}

impl<'r> sqlx::Decode<'r, sqlx::Sqlite> for YearMonthDay {
    fn decode(value: sqlx::sqlite::SqliteValueRef<'r>) -> Result<Self, sqlx::error::BoxDynError> {
        let s = <&str as sqlx::Decode<sqlx::Sqlite>>::decode(value)?;
        Ok(s.parse()?)
    }
}

impl std::str::FromStr for YearMonthDay {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let [year, month, day] = s.split('-').collect::<Vec<_>>()[..] else {
            return Err(format!("invalid date format: {s}"));
        };

        let year = year.parse().map_err(|_| format!("invalid year: {year}"))?;
        let month = month
            .parse()
            .map_err(|_| format!("invalid month: {month}"))?;
        let day = day.parse().map_err(|_| format!("invalid day: {day}"))?;

        Ok(Self { year, month, day })
    }
}

impl<'de> Deserialize<'de> for YearMonthDay {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Form data for registering or editing a lunch.
#[derive(Debug, Deserialize)]
pub struct LunchForm {
    pub name: String,
    #[serde(deserialize_with = "empty_as_none")]
    pub ole_magnus: Option<i64>,
    #[serde(deserialize_with = "empty_as_none")]
    pub mathias: Option<i64>,
    #[serde(deserialize_with = "empty_as_none")]
    pub sander: Option<i64>,
    #[serde(deserialize_with = "empty_as_none")]
    pub place: Option<Place>,
    #[serde(default)]
    pub date: YearMonthDay,
}

impl LunchForm {
    /// Check if the ratings fields are valid.
    fn is_ratings_valid(&self) -> bool {
        let ratings: Vec<i64> = [self.ole_magnus, self.mathias, self.sander]
            .into_iter()
            .flatten()
            .collect();
        !self.name.trim().is_empty()
            && !ratings.is_empty()
            && ratings.iter().all(|r| (1..=100).contains(r))
    }

    /// Check if the form is valid.
    pub fn is_valid(&self) -> bool {
        self.is_ratings_valid()
    }
}

/// Treats an empty form field as `None`, since browsers submit blank inputs as `""`.
fn empty_as_none<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: std::str::FromStr<Err: std::fmt::Display>,
{
    let value = String::deserialize(deserializer)?;
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    value.parse().map(Some).map_err(serde::de::Error::custom)
}
