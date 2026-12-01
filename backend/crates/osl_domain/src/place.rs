use std::num::NonZeroU8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place(NonZeroU8);

impl Place {
    #[must_use]
    pub const fn new(place: u8) -> Option<Self> {
        match NonZeroU8::new(place) {
            Some(place) => Some(Self(place)),
            None => None,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        trimmed
            .parse::<NonZeroU8>()
            .map(Self)
            .map_err(|_| format!("Place must be a whole number from 1 to 255, got '{trimmed}'"))
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0.get()
    }
}

impl std::fmt::Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_places() {
        assert_eq!(Place::parse(" 2 ").unwrap().get(), 2);
        assert_eq!(Place::parse("255").unwrap().get(), 255);
    }

    #[test]
    fn rejects_non_places() {
        for raw in ["0", "-1", "256", "1.5", "first", ""] {
            assert!(Place::parse(raw).is_err(), "accepted {raw}");
        }
    }
}
