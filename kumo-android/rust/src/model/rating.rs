use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RatingOutOfRange {
    pub value: u8,
    pub min: u8,
    pub max: u8,
}

impl fmt::Display for RatingOutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "rating {} out of range ({}..={})",
            self.value, self.min, self.max
        )
    }
}

impl std::error::Error for RatingOutOfRange {}

pub type OutOfRangeError = RatingOutOfRange;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct BoundedRating<const MIN: u8, const MAX: u8>(u8);

impl<const MIN: u8, const MAX: u8> BoundedRating<MIN, MAX> {
    pub fn new(value: u8) -> Result<Self, RatingOutOfRange> {
        if (MIN..=MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(RatingOutOfRange {
                value,
                min: MIN,
                max: MAX,
            })
        }
    }

    pub fn from_u8(value: u8) -> Result<Self, RatingOutOfRange> {
        Self::new(value)
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

impl<const MIN: u8, const MAX: u8> fmt::Display for BoundedRating<MIN, MAX> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl<const MIN: u8, const MAX: u8> TryFrom<u8> for BoundedRating<MIN, MAX> {
    type Error = RatingOutOfRange;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl<const MIN: u8, const MAX: u8> From<BoundedRating<MIN, MAX>> for u8 {
    fn from(rating: BoundedRating<MIN, MAX>) -> Self {
        rating.0
    }
}

pub type Enjoyment = BoundedRating<1, 10>;
pub type TaskPriority = BoundedRating<1, 10>;
pub type EventPriority = BoundedRating<1, 3>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_bounds() {
        assert!(Enjoyment::new(0).is_err());
        assert_eq!(Enjoyment::new(1).unwrap().get(), 1);
        assert_eq!(Enjoyment::new(10).unwrap().get(), 10);
        assert!(Enjoyment::new(11).is_err());

        assert!(EventPriority::new(0).is_err());
        assert_eq!(EventPriority::new(3).unwrap().get(), 3);
        assert!(EventPriority::new(4).is_err());
    }
}
