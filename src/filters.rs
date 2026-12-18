use crate::data::Collectible;
use std::{cmp::Ordering, fmt};

impl Collectible {
    pub(crate) fn matches_query(&self, lower: &str) -> bool {
        lower.is_empty()
            || [&self.name, &self.kind, &self.rarity, &self.key]
                .iter()
                .any(|s| s.to_lowercase().contains(lower))
            || ability_matches(&self.ability, lower)
    }
}

fn ability_matches(ability: &str, lower: &str) -> bool {
    let text = ability.to_lowercase();
    // Inline stat icons expand to words. A fragment like "heal" should
    // still find "healed", but not the label of every heart icon.
    let stats = ["health", "power"];
    if stats.iter().any(|stat| stat.contains(lower)) {
        return text
            .split(|c: char| !c.is_alphabetic())
            .any(|word| word == lower || (!stats.contains(&word) && word.contains(lower)));
    }
    text.contains(lower)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stat {
    Mana,
    Power,
    Health,
}

impl Stat {
    pub const ALL: [Self; 3] = [Self::Mana, Self::Power, Self::Health];

    pub fn value(self, card: &Collectible) -> Option<u64> {
        match self {
            Self::Mana => card.mana,
            Self::Power => card.power,
            Self::Health => card.health,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mana => "Mana",
            Self::Power => "Power",
            Self::Health => "Health",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Sort {
    stat: Option<Stat>,
    descending: bool,
}

impl Sort {
    pub fn choices() -> Vec<Self> {
        [
            None,
            Some(Stat::Mana),
            Some(Stat::Power),
            Some(Stat::Health),
        ]
        .into_iter()
        .flat_map(|stat| [false, true].map(|descending| Self { stat, descending }))
        .collect()
    }

    // The catalog is already alphabetized. Preserve that order for tied values.
    pub fn apply(self, ids: &mut [usize], cards: &[Collectible]) {
        if let Some(stat) = self.stat {
            ids.sort_unstable_by(|&a, &b| {
                match (stat.value(&cards[a]), stat.value(&cards[b])) {
                    (Some(x), Some(y)) if self.descending => y.cmp(&x),
                    (Some(x), Some(y)) => x.cmp(&y),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => Ordering::Equal,
                }
                .then_with(|| a.cmp(&b))
            });
        } else if self.descending {
            ids.reverse();
        }
    }
}

impl fmt::Display for Sort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(stat) = self.stat {
            write!(
                f,
                "{}: {}",
                stat.label(),
                if self.descending {
                    "high to low"
                } else {
                    "low to high"
                }
            )
        } else {
            f.write_str(if self.descending {
                "Name: Z to A"
            } else {
                "Name: A to Z"
            })
        }
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Range {
    pub min: Option<u64>,
    pub max: Option<u64>,
}

impl Range {
    pub fn accepts(self, value: Option<u64>) -> bool {
        if self.min.is_none() && self.max.is_none() {
            return true;
        }
        value
            .is_some_and(|n| self.min.is_none_or(|lo| n >= lo) && self.max.is_none_or(|hi| n <= hi))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_icons_require_full_labels_but_rules_still_match_fragments() {
        let stats =
            crate::data::plain_description("I get +2<sprite name=power>/+2<sprite name=health>.");
        assert!(!ability_matches(&stats, "heal"));
        assert!(!ability_matches(&stats, "pow"));
        assert!(ability_matches(&stats, "health"));
        assert!(ability_matches(&stats, "+2 power"));
        assert!(ability_matches("Heal 6 damage.", "heal"));
        assert!(ability_matches(
            "When an ally is healed, I get +1 power/+1 health.",
            "heal"
        ));
    }

    #[test]
    fn zero_is_a_stat_but_a_spell_has_no_power() {
        assert!(Range::default().accepts(None));
        let zero = Range {
            min: Some(0),
            max: Some(0),
        };
        assert!(zero.accepts(Some(0)));
        assert!(!zero.accepts(Some(1)));
        assert!(!zero.accepts(None));
    }

    #[test]
    fn numeric_order_keeps_ties_alphabetical_and_missing_stats_last() {
        let cards = [Some(2), None, Some(10), Some(0), Some(2)].map(|power| Collectible {
            name: String::new(),
            key: String::new(),
            kind: String::new(),
            rarity: String::new(),
            alignment: None,
            mana: None,
            power,
            health: None,
            ability: String::new(),
            variants: vec![],
            art: None,
            portrait: None,
        });
        for (descending, expected) in [(false, [3, 0, 4, 2, 1]), (true, [2, 0, 4, 3, 1])] {
            let mut ids = [0, 1, 2, 3, 4];
            Sort {
                stat: Some(Stat::Power),
                descending,
            }
            .apply(&mut ids, &cards);
            assert_eq!(ids, expected);
        }
    }
}
