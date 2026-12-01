//! Volatile diagnostic READ fixture for a single-core cold boot. Every all-zero
//! field is valid at boot. Only the S-EL1 code can access this state.

const BEGIN: u64 = 0xc3004a10;
const COMPLETE: u64 = 0xc3004a11;
const POLL: u64 = 0xc3004a12;
const FAIL: u64 = 0xc3004a13;
const TIMEOUT_TICKS: u64 = 1_250_000;
const INITIAL: u64 = 0x43464731;
const EXPECTED: u64 = 0x43464732;

#[repr(C)]
#[derive(Debug, Eq, PartialEq)]
pub struct Reply(i64, u64);

#[repr(C)]
#[derive(Default, Debug, Eq, PartialEq)]
pub struct State {
    last_ticket: u64,
    deadline: u64, // zero denotes no pending read
    last_counter: u64,
    clock_failed: u64,
    committed: u64, // zero denotes the cold-boot INITIAL word
}

impl State {
    pub fn request(&mut self, fid: u64, x1: u64, x2: u64, reserved: u64, now: u64) -> Reply {
        match fid {
            BEGIN | POLL if x1 | x2 | reserved != 0 => return Reply(-2, 0),
            COMPLETE if reserved != 0 => return Reply(-2, 0),
            FAIL if x2 | reserved != 0 => return Reply(-2, 0),
            BEGIN | COMPLETE | POLL | FAIL => (),
            _ => return Reply(-1, 0),
        }
        if self.clock_failed != 0 || now < self.last_counter {
            self.clock_failed = 1;
            self.deadline = 0;
            return Reply(-75, 0);
        }
        self.last_counter = now;
        let expired = self.deadline != 0 && now >= self.deadline;
        match fid {
            BEGIN => {
                if self.deadline != 0 && !expired {
                    return Reply(-16, 0);
                }
                self.deadline = 0;
                let Some(ticket) = self.last_ticket.checked_add(1) else { return Reply(-75, 0); };
                let Some(deadline) = now.checked_add(TIMEOUT_TICKS) else { return Reply(-75, 0); };
                self.last_ticket = ticket;
                self.deadline = deadline;
                Reply(0, ticket)
            }
            COMPLETE | FAIL => {
                if self.deadline == 0 || x1 != self.last_ticket {
                    return Reply(-116, 0);
                }
                self.deadline = 0;
                if expired {
                    return Reply(-110, 0);
                }
                if fid == FAIL {
                    return Reply(-5, 0);
                }
                if x2 != EXPECTED {
                    return Reply(-74, 0);
                }
                self.committed = EXPECTED;
                Reply(0, 0)
            }
            _ => {
                let active = if self.committed == 0 { INITIAL } else { self.committed };
                if expired {
                    self.deadline = 0;
                    Reply(-110, active)
                } else {
                    Reply(0, active)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validated_word_becomes_visible_only_after_matching_completion() {
        let mut s = State::default();
        assert_eq!(s.request(POLL, 0, 0, 0, 4), Reply(0, INITIAL));
        assert_eq!(s.request(BEGIN, 0, 0, 0, 5), Reply(0, 1));
        assert_eq!(s.request(BEGIN, 0, 0, 0, 5), Reply(-16, 0));
        assert_eq!(s.request(COMPLETE, 2, EXPECTED, 0, 6), Reply(-116, 0));
        assert_eq!(s.request(POLL, 0, 0, 0, 6), Reply(0, INITIAL));
        assert_eq!(s.request(COMPLETE, 1, EXPECTED, 0, 5 + TIMEOUT_TICKS - 1), Reply(0, 0));
        assert_eq!(s.request(COMPLETE, 1, EXPECTED, 0, 5 + TIMEOUT_TICKS), Reply(-116, 0));
        assert_eq!(s.request(POLL, 0, 0, 0, 5 + TIMEOUT_TICKS), Reply(0, EXPECTED));
        assert_eq!(s.request(BEGIN, 0, 0, 0, 5 + TIMEOUT_TICKS), Reply(0, 2));
        assert_eq!(s.request(COMPLETE, 2, EXPECTED | 1 << 32, 0, 6 + TIMEOUT_TICKS), Reply(-74, 0));
        assert_eq!(s.request(COMPLETE, 2, EXPECTED, 0, 7 + TIMEOUT_TICKS), Reply(-116, 0));
        assert_eq!(s.request(POLL, 0, 0, 0, 7 + TIMEOUT_TICKS), Reply(0, EXPECTED));
    }

    #[test]
    fn each_operation_treats_exact_deadline_as_expired() {
        for fid in [BEGIN, COMPLETE, POLL, FAIL] {
            let mut s = State::default();
            assert_eq!(s.request(BEGIN, 0, 0, 0, 0), Reply(0, 1));
            assert_eq!(s.request(POLL, 0, 0, 0, TIMEOUT_TICKS - 1), Reply(0, INITIAL));
            // An unrelated ticket cannot retire the pending request, even at the deadline.
            assert_eq!(s.request(COMPLETE, 2, EXPECTED, 0, TIMEOUT_TICKS), Reply(-116, 0));
            let (ticket, data, expected) = match fid {
                BEGIN => (0, 0, Reply(0, 2)),
                COMPLETE => (1, EXPECTED, Reply(-110, 0)),
                FAIL => (1, 0, Reply(-110, 0)),
                _ => (0, 0, Reply(-110, INITIAL)),
            };
            assert_eq!(s.request(fid, ticket, data, 0, TIMEOUT_TICKS), expected);
            assert_eq!(s.request(COMPLETE, 1, EXPECTED, 0, TIMEOUT_TICKS), Reply(-116, 0));
            assert_eq!(s.request(POLL, 0, 0, 0, TIMEOUT_TICKS + 1), Reply(0, INITIAL));
        }
    }

    #[test]
    fn malformed_calls_leave_all_state_untouched_at_and_after_deadline() {
        let mut s = State::default();
        s.request(BEGIN, 0, 0, 0, 99);
        let original = State { last_ticket: 1, deadline: 99 + TIMEOUT_TICKS, last_counter: 99,
                               ..State::default() };
        for bit in [1, 1 << 63] {
            for fid in [BEGIN, POLL] {
                for (x1, x2, tail) in [(bit, 0, 0), (0, bit, 0), (0, 0, bit)] {
                    assert_eq!(s.request(fid, x1, x2, tail, 99 + TIMEOUT_TICKS), Reply(-2, 0));
                    assert_eq!(s, original);
                }
            }
            assert_eq!(s.request(COMPLETE, 1, EXPECTED, bit, u64::MAX), Reply(-2, 0));
            assert_eq!(s, original);
            for (data, tail) in [(bit, 0), (0, bit)] {
                assert_eq!(s.request(FAIL, 1, data, tail, u64::MAX), Reply(-2, 0));
                assert_eq!(s, original);
            }
        }
        assert_eq!(s.request(BEGIN | 1 << 32, 0, 0, 0, u64::MAX), Reply(-1, 0));
        assert_eq!(s, original);
    }

    #[test]
    fn backend_failure_retires_only_its_own_read_and_preserves_the_committed_value() {
        let mut s = State::default();
        assert_eq!(s.request(BEGIN, 0, 0, 0, 1), Reply(0, 1));
        assert_eq!(s.request(FAIL, 1, 0, 0, 2), Reply(-5, 0));
        assert_eq!(s.request(FAIL, 1, 0, 0, 3), Reply(-116, 0));
        assert_eq!(s.request(POLL, 0, 0, 0, 4), Reply(0, INITIAL));

        assert_eq!(s.request(BEGIN, 0, 0, 0, 5), Reply(0, 2));
        assert_eq!(s.request(FAIL, 1, 0, 0, 6), Reply(-116, 0));
        assert_eq!(s.request(COMPLETE, 2, EXPECTED, 0, 7), Reply(0, 0));
        assert_eq!(s.request(BEGIN, 0, 0, 0, 8), Reply(0, 3));
        assert_eq!(s.request(FAIL, 3, 0, 0, 9), Reply(-5, 0));
        assert_eq!(s.request(COMPLETE, 3, EXPECTED, 0, 10), Reply(-116, 0));
        assert_eq!(s.request(POLL, 0, 0, 0, 11), Reply(0, EXPECTED));
    }

    #[test]
    fn ticket_and_counter_failures_cannot_reuse_a_grant() {
        let mut s = State { last_ticket: u64::MAX - 1, ..State::default() };
        assert_eq!(s.request(BEGIN, 0, 0, 0, 100), Reply(0, u64::MAX));
        assert_eq!(s.request(COMPLETE, u64::MAX, EXPECTED, 0, 101), Reply(0, 0));
        assert_eq!(s.request(BEGIN, 0, 0, 0, 102), Reply(-75, 0));
        assert_eq!(s.request(POLL, 0, 0, 0, 102), Reply(0, EXPECTED));
        let mut s = State::default();
        assert_eq!(s.request(BEGIN, 0, 0, 0, u64::MAX - TIMEOUT_TICKS + 1), Reply(-75, 0));
        assert_eq!(s.last_ticket, 0);
        assert_eq!(s.request(BEGIN, 0, 0, 0, 0), Reply(-75, 0));
        assert_eq!(s.request(POLL, 0, 0, 0, u64::MAX), Reply(-75, 0));
        let mut s = State::default();
        s.request(BEGIN, 0, 0, 0, 20);
        assert_eq!(s.request(COMPLETE, 1, EXPECTED, 0, 19), Reply(-75, 0));
        assert_eq!(s.request(COMPLETE, 1, EXPECTED, 0, 21), Reply(-75, 0));
        assert_eq!(s.committed, 0);
    }
}
