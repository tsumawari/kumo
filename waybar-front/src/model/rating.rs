//! Generic bounded integer rating (`MIN..=MAX`) used for Task enjoyment (1–10),
//! Task priority (1–10), and CalendarEvent priority (1–3).

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BoundedRating<const MIN: u8, const MAX: u8>(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfRangeError {
    pub value: u8,
    pub min: u8,
    pub max: u8,
}

impl fmt::Display for OutOfRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "value {} is out of allowed range {}..={}",
            self.value, self.min, self.max
        )
    }
}

impl std::error::Error for OutOfRangeError {}

impl<const MIN: u8, const MAX: u8> BoundedRating<MIN, MAX> {
    #[allow(dead_code)]
    pub const MIN_VAL: u8 = MIN;
    #[allow(dead_code)]
    pub const MAX_VAL: u8 = MAX;

    pub fn new(value: u8) -> Result<Self, OutOfRangeError> {
        if (MIN..=MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(OutOfRangeError {
                value,
                min: MIN,
                max: MAX,
            })
        }
    }

    #[allow(dead_code)]
    pub fn clamped(value: u8) -> Self {
        Self(value.clamp(MIN, MAX))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl<const MIN: u8, const MAX: u8> fmt::Display for BoundedRating<MIN, MAX> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.0, MAX)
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
        assert!(Enjoyment::new(1).is_ok());
        assert!(Enjoyment::new(10).is_ok());
        assert!(Enjoyment::new(0).is_err());
        assert!(Enjoyment::new(11).is_err());

        assert!(EventPriority::new(1).is_ok());
        assert!(EventPriority::new(3).is_ok());
        assert!(EventPriority::new(0).is_err());
        assert!(EventPriority::new(4).is_err());
    }
}
