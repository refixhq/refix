use bytes::Bytes;
use std::{array, iter, vec};

use crate::Event;

/// Something the session wants its driver to do.
#[derive(Clone, Debug)]
pub enum Effect {
    /// Report something to the application.
    Report(Event),
    /// Store a message this side is sending, under its sequence number.
    ///
    /// The driver has to store it before it transmits the same bytes.
    Journal { sequence: u64, bytes: Bytes },
    /// Write these bytes to the connection.
    Transmit(Bytes),
    /// Open a connection to the counterparty.
    ///
    /// The driver tells the session whether it opened.
    Connect,
    /// Close the connection.
    Disconnect,
}

/// How many effects are held without allocating.
const INLINE: usize = 3;

/// The effects of one call into the session.
///
/// They must be carried out in the order they come.
#[derive(Debug, Default)]
#[must_use = "the driver has to carry out the effects"]
pub struct Effects {
    inline: [Option<Effect>; INLINE],
    len: usize,
    overflow: Vec<Effect>,
}

impl Effects {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn push(&mut self, effect: Effect) {
        match self.inline.get_mut(self.len) {
            Some(slot) => *slot = Some(effect),
            None => self.overflow.push(effect),
        }
        self.len += 1;
    }
}

impl IntoIterator for Effects {
    type Item = Effect;
    type IntoIter = IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter(self.inline.into_iter().flatten().chain(self.overflow))
    }
}

/// The effects of one call, each handed over once.
#[derive(Debug)]
pub struct IntoIter(
    iter::Chain<iter::Flatten<array::IntoIter<Option<Effect>, INLINE>>, vec::IntoIter<Effect>>,
);

impl Iterator for IntoIter {
    type Item = Effect;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_over_effects_in_the_order_pushed() {
        let mut effects = Effects::new();
        for sequence in 1..=5 {
            effects.push(journal(sequence));
        }

        let sequences: Vec<u64> = effects.into_iter().map(sequence_of).collect();

        assert_eq!(sequences, [1, 2, 3, 4, 5]);
    }

    #[test]
    fn a_call_with_nothing_to_do_has_no_effects() {
        assert!(Effects::new().into_iter().next().is_none());
    }

    fn journal(sequence: u64) -> Effect {
        Effect::Journal {
            sequence,
            bytes: Bytes::new(),
        }
    }

    fn sequence_of(effect: Effect) -> u64 {
        match effect {
            Effect::Journal { sequence, .. } => sequence,
            other => panic!("{other:?} is not a journal effect"),
        }
    }
}
