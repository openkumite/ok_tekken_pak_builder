//! The arena crowd's cheers (Underground, Arena): at a big hit (0x2224A0) and at the K.O. (0x2225B8). The fight counts
//! them; `crate::ambience` plays them.
use super::Phase;

/// The damage a hit or a throw cheers from, and the frames between two such cheers.
const BIG: i32 = 0x16;
const WAIT: u32 = 0x1E;

#[derive(Clone, Debug, Default)]
pub struct Roar {
    /// The cheers so far, at big hits and at K.O.s.
    pub hits: u32,
    pub kos: u32,
    wait: u32,
    /// The round's K.O. cheer was given (+4): no more till the next one.
    over: bool,
    /// Each fighter's move and the throw damage it took in it (+0x164).
    thrown: Vec<(u32, i32)>,
}

impl Roar {
    /// A frame's end: the damage of each hit, and each fighter's move and what a throw took from it.
    pub fn step(&mut self, phase: Phase, hits: impl IntoIterator<Item = u32>, thrown: impl IntoIterator<Item = (u32, i32)>) {
        self.wait = self.wait.saturating_sub(1);
        let mut big = hits.into_iter().any(|d| d as i32 >= BIG);
        for (k, (mv, d)) in thrown.into_iter().enumerate() {
            if self.thrown.len() <= k {
                self.thrown.push((mv, 0));
            }
            let sum = &mut self.thrown[k];
            if sum.0 != mv {
                *sum = (mv, 0);
            }
            sum.1 += d;
            big |= d != 0 && sum.1 >= BIG;
        }
        match phase {
            Phase::Intro(..) | Phase::Start(_) => self.over = false,
            _ if self.over => return,
            _ => {}
        }
        if big && self.wait == 0 {
            (self.hits, self.wait) = (self.hits + 1, WAIT);
        }
        // (the K.O. table's line 1 is TIME UP)
        if matches!(phase, Phase::Over(_, ko, _) if ko != 1) {
            (self.kos, self.over) = (self.kos + 1, true);
        }
    }
}

#[test]
fn the_crowd_cheers_big_hits_and_one_ko_a_round() {
    let mut r = Roar::default();
    let fight = Phase::Fight;
    r.step(fight, [21], []);
    assert_eq!(r.hits, 0);
    r.step(fight, [22], []);
    r.step(fight, [40], []);
    assert_eq!(r.hits, 1, "none again within half a second");
    (0..30).for_each(|_| r.step(fight, [], []));
    // a throw's damage adds up in one move, not over two
    r.step(fight, [], [(7, 15), (1, 0)]);
    r.step(fight, [], [(8, 15), (1, 0)]);
    assert_eq!(r.hits, 1);
    r.step(fight, [], [(8, 10), (1, 0)]);
    assert_eq!(r.hits, 2);
    (0..30).for_each(|_| r.step(fight, [], []));
    r.step(Phase::Over(None, 1, 0), [], []);
    assert_eq!(r.kos, 0, "TIME UP");
    r.step(Phase::Start(0), [], []);
    r.step(Phase::Over(Some(0), 0, 0), [30], []);
    r.step(Phase::Over(Some(0), 0, 1), [30], []);
    assert_eq!((r.hits, r.kos), (3, 1));
}
