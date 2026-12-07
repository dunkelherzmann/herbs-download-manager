//! Rounds of retrying failed downloads once the queue is done (§11.2, Q5–Q7): which download gets a round and when.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A failed download's place in the rounds, kept in `queue.json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Round {
    /// Rounds already made for it.
    pub made: u32,
    /// When its next round starts (seconds since 1970); none until the queue is done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<i64>,
}

/// The downloads whose last failure may pass, by id.
pub(super) type Rounds = BTreeMap<u64, Round>;

/// The queue is done: each download still failed with fewer than `times` rounds made gets its next round at `due`.
/// Whether any did.
pub(super) fn plan(rounds: &mut Rounds, still_failed: impl Fn(u64) -> bool, times: u32, due: i64) -> bool {
    let mut any = false;
    for (id, round) in rounds.iter_mut() {
        if round.due.is_none() && round.made < times && still_failed(*id) {
            round.due = Some(due);
            any = true;
        }
    }
    any
}

/// The downloads whose round has come at `now`, oldest first; each round is counted and its time cleared.
pub(super) fn take_due(rounds: &mut Rounds, now: i64) -> Vec<u64> {
    let mut ids = Vec::new();
    for (id, round) in rounds.iter_mut() {
        if round.due.is_some_and(|due| due <= now) {
            round.due = None;
            round.made += 1;
            ids.push(*id);
        }
    }
    ids
}

/// When the next round starts and its number (the highest among the downloads due then).
pub(super) fn next(rounds: &Rounds) -> Option<(i64, u32)> {
    let due = rounds.values().filter_map(|r| r.due).min()?;
    let number = rounds.values().filter(|r| r.due == Some(due)).map(|r| r.made + 1).max()?;
    Some((due, number))
}

/// The rounds end (Stop Retrying, Stop Queue, Q5 off): no round is due, and a download whose run is still going
/// when they end gets none when it fails again; it leaves the rounds when it finishes, or is resumed, restarted or
/// deleted.
pub(super) fn end(rounds: &mut Rounds) {
    for round in rounds.values_mut() {
        *round = Round { made: u32::MAX, due: None };
    }
}

/// A new queue run: the downloads whose rounds an earlier stop ended start again from none.
pub(super) fn forget_ended(rounds: &mut Rounds) {
    rounds.retain(|_, round| round.made != u32::MAX);
}

/// Brings every due round forward to `now` (Retry Now).
pub(super) fn bring_forward(rounds: &mut Rounds, now: i64) {
    for round in rounds.values_mut() {
        if round.due.is_some() {
            round.due = Some(now);
        }
    }
}

/// A wait as the footer shows it: "4:12", "60:00".
pub(super) fn minutes_seconds(seconds: i64) -> String {
    let seconds = seconds.max(0);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ended_rounds_are_never_planned_again() {
        let mut rounds = Rounds::new();
        rounds.insert(1, Round { made: 0, due: Some(50) });
        rounds.insert(2, Round { made: 1, due: None });
        end(&mut rounds);
        assert_eq!(next(&rounds), None);
        assert!(!plan(&mut rounds, |_| true, 10, 100));
        assert_eq!(next(&rounds), None);
        forget_ended(&mut rounds);
        assert!(rounds.is_empty(), "a new queue run starts them from none");
    }

    #[test]
    fn a_round_is_planned_only_for_failed_downloads_with_rounds_left() {
        let mut rounds = Rounds::new();
        rounds.insert(1, Round { made: 0, due: None });
        rounds.insert(2, Round { made: 3, due: None });
        rounds.insert(3, Round { made: 1, due: None });
        rounds.insert(4, Round { made: 0, due: Some(50) });
        assert!(plan(&mut rounds, |id| id != 3, 3, 100));
        assert_eq!(rounds[&1].due, Some(100));
        assert_eq!(rounds[&2].due, None, "Q6 rounds made");
        assert_eq!(rounds[&3].due, None, "no longer failed");
        assert_eq!(rounds[&4].due, Some(50), "already due");
        assert!(!plan(&mut rounds, |id| id != 3, 3, 200), "nothing new");
    }

    #[test]
    fn due_rounds_are_counted_once() {
        let mut rounds = Rounds::new();
        rounds.insert(7, Round { made: 1, due: Some(100) });
        rounds.insert(3, Round { made: 0, due: Some(100) });
        rounds.insert(5, Round { made: 0, due: Some(101) });
        assert_eq!(next(&rounds), Some((100, 2)));
        assert_eq!(take_due(&mut rounds, 99), Vec::<u64>::new());
        assert_eq!(take_due(&mut rounds, 100), vec![3, 7], "oldest first");
        assert_eq!((rounds[&7].made, rounds[&7].due), (2, None));
        assert_eq!(take_due(&mut rounds, 100), Vec::<u64>::new());
        assert_eq!(next(&rounds), Some((101, 1)));
        bring_forward(&mut rounds, 60);
        assert_eq!(rounds[&5].due, Some(60));
        assert_eq!(rounds[&3].due, None);
    }

    #[test]
    fn waits_read_as_minutes_and_seconds() {
        assert_eq!(minutes_seconds(252), "4:12");
        assert_eq!(minutes_seconds(3600), "60:00");
        assert_eq!(minutes_seconds(5), "0:05");
        assert_eq!(minutes_seconds(-3), "0:00");
    }
}
