//! Output that the page has not painted yet. A request to the page can fail
//! after it was answered, so each block is kept until its reading is confirmed
//! and every request can be repeated without changing the result.
use std::{collections::VecDeque, sync::Mutex};

/// Tauri delivers smaller blocks inside the message itself, which cannot be lost.
const DIRECT: usize = 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Delivery {
    Direct(Vec<u8>),
    /// The page asks for the block that starts at this position.
    Held {
        at: u64,
        size: usize,
    },
}

#[derive(Default)]
struct State {
    sent: u64,
    painted: u64,
    held: VecDeque<(u64, Vec<u8>)>,
    turn: u64,
}
#[derive(Default)]
pub struct Outbox(Mutex<State>);
impl Outbox {
    pub fn deliver(&self, bytes: Vec<u8>) -> Delivery {
        let mut state = self.0.lock().unwrap();
        let (at, size) = (state.sent, bytes.len());
        state.sent += size as u64;
        if size < DIRECT {
            return Delivery::Direct(bytes);
        }
        state.held.push_back((at, bytes));
        Delivery::Held { at, size }
    }
    pub fn read(&self, at: u64) -> Option<Vec<u8>> {
        let state = self.0.lock().unwrap();
        let (_, bytes) = state.held.iter().find(|(start, _)| *start == at)?;
        Some(bytes.clone())
    }
    /// Takes the total painted since the start and returns what is new in it.
    pub fn painted(&self, total: u64) -> usize {
        let mut state = self.0.lock().unwrap();
        let total = total.min(state.sent);
        let fresh = total.saturating_sub(state.painted);
        state.painted += fresh;
        while let Some((at, bytes)) = state.held.front()
            && at + bytes.len() as u64 <= state.painted
        {
            state.held.pop_front();
        }
        fresh as usize
    }
    /// Runs each numbered write once. A failed one may be tried again.
    pub fn once<E>(&self, turn: u64, write: impl FnOnce() -> Result<(), E>) -> Result<(), E> {
        let mut state = self.0.lock().unwrap();
        if turn > state.turn {
            write()?;
            state.turn = turn;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_can_be_read_again_until_it_is_painted() {
        let outbox = Outbox::default();
        assert_eq!(outbox.deliver(vec![1; 10]), Delivery::Direct(vec![1; 10]));
        let held = outbox.deliver(vec![2; 5000]);
        assert_eq!(held, Delivery::Held { at: 10, size: 5000 });
        outbox.deliver(vec![3; 2000]);
        for _ in 0..2 {
            assert_eq!(outbox.read(10), Some(vec![2; 5000]));
        }
        assert_eq!(outbox.read(11), None);
        assert_eq!(outbox.painted(10), 10);
        assert_eq!(outbox.painted(5009), 4999);
        assert!(outbox.read(10).is_some());
        assert_eq!(outbox.painted(5010), 1);
        assert_eq!(outbox.read(10), None);
        // Repeated and late confirmations do not release more output.
        assert_eq!((outbox.painted(5010), outbox.painted(10)), (0, 0));
        assert_eq!(outbox.painted(u64::MAX), 2000);
        assert!(outbox.0.lock().unwrap().held.is_empty());
    }

    #[test]
    fn a_repeated_write_runs_once_and_a_failed_one_can_be_retried() {
        let outbox = Outbox::default();
        let mut text = String::new();
        assert!(outbox.once(1, || Err("llena")).is_err());
        for turn in [1, 1, 2, 1] {
            outbox
                .once(turn, || {
                    text.push_str(&turn.to_string());
                    Ok::<_, ()>(())
                })
                .unwrap();
        }
        assert_eq!(text, "12");
    }
}
