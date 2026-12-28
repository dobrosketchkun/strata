//! Dormant chunks only. The index, rather than the presence of a file, tells
//! us which copy is current after a page has been edited and evicted again.
use crate::Cell;
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet, VecDeque},
    fs, io,
    io::Write,
    path::Path,
    sync::Arc,
};

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_PAGES: usize = 1024;

#[derive(Clone)]
enum Stored {
    Recent(Arc<[u8]>),
    Disk(Arc<tempfile::TempPath>),
}

// A checkpoint clones the index only. Each generation of a spilled page has
// its own filename until both the game and the writer release it.
#[derive(Clone)]
pub(super) struct Cache {
    pages: HashMap<Cell, Stored>,
    recent: VecDeque<Cell>,
    bytes: usize,
    dir: Arc<tempfile::TempDir>,
}

impl Cache {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            dir: Arc::new(tempfile::tempdir()?),
            pages: HashMap::new(),
            recent: VecDeque::new(),
            bytes: 0,
        })
    }

    pub fn keys(&self) -> impl Iterator<Item = Cell> + '_ {
        self.pages.keys().copied()
    }

    pub fn read(&self, k: Cell) -> io::Result<Option<Cow<'_, [u8]>>> {
        match self.pages.get(&k) {
            Some(Stored::Recent(bytes)) => Ok(Some(Cow::Borrowed(bytes))),
            Some(Stored::Disk(path)) => Ok(Some(Cow::Owned(fs::read(&**path)?))),
            None => Ok(None),
        }
    }

    // Called only after every incoming page is valid and fits the particle budget.
    pub fn activate(&mut self, active: &HashSet<Cell>) {
        let mut changed = false;
        for k in active {
            if let Some(Stored::Recent(bytes)) = self.pages.remove(k) {
                self.bytes -= bytes.len();
                changed = true;
            }
        }
        if changed {
            self.recent.retain(|k| !active.contains(k));
        }
    }

    pub fn insert(&mut self, k: Cell, bytes: Vec<u8>) {
        debug_assert!(!self.pages.contains_key(&k));
        self.bytes += bytes.len();
        self.recent.push_back(k);
        self.pages.insert(k, Stored::Recent(bytes.into()));
    }

    // A shift can temporarily add one window beyond the budget. Spread the
    // excess writes over the following ticks, draining before the next shift.
    pub fn trim(&mut self, limit: usize) -> io::Result<()> {
        for _ in 0..limit {
            if self.bytes <= MAX_BYTES && self.recent.len() <= MAX_PAGES {
                break;
            }
            self.spill()?;
        }
        Ok(())
    }

    pub(super) fn spill(&mut self) -> io::Result<()> {
        self.spill_in(self.dir.clone().path())
    }

    fn spill_in(&mut self, dir: &Path) -> io::Result<()> {
        let k = self.recent[0];
        let entry = self.pages.get_mut(&k).unwrap();
        let Stored::Recent(bytes) = entry else {
            unreachable!()
        };
        // An interrupted write must leave the authoritative copy in memory.
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(bytes)?;
        self.bytes -= bytes.len();
        self.recent.pop_front();
        *entry = Stored::Disk(Arc::new(file.into_temp_path()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mine::{Mine, HOME};

    #[test]
    fn both_limits_preserve_the_latest_chunk() {
        let mut cache = Cache::new().unwrap();
        for i in 0..MAX_PAGES + 2 {
            cache.insert((i as i32, 0), vec![11]);
        }
        let first = (0, 0);
        cache.trim(1).unwrap();
        assert_eq!(cache.recent.len(), MAX_PAGES + 1);
        assert_eq!(&*cache.read(first).unwrap().unwrap(), &[11]);
        assert!(matches!(cache.pages[&first], Stored::Disk(_)));
        cache.activate(&HashSet::from([first, (1, 0), (4, 0)]));
        assert!(cache.read(first).unwrap().is_none());
        assert_eq!(cache.bytes, MAX_PAGES - 1);
        cache.insert(first, vec![24; MAX_BYTES]);
        assert_eq!(cache.read(first).unwrap().unwrap()[0], 24);
        // Only one extra page may spill on an ordinary stationary tick.
        cache.trim(1).unwrap();
        assert!(matches!(cache.pages[&(2, 0)], Stored::Disk(_)));
        assert!(matches!(cache.pages[&(3, 0)], Stored::Recent(_)));
        cache.activate(&HashSet::from([first]));
        cache.trim(usize::MAX).unwrap();
        assert_eq!(cache.bytes, MAX_PAGES - 2);
        assert!(cache.read(first).unwrap().is_none());
    }

    #[test]
    fn failed_spill_keeps_the_page_in_memory() {
        let mut cache = Cache::new().unwrap();
        let k = (-3, 7);
        cache.insert(k, vec![1, 2, 3]);
        assert!(cache.spill_in(&cache.dir.path().join("missing")).is_err());
        assert_eq!(cache.bytes, 3);
        assert_eq!(cache.recent.front(), Some(&k));
        assert_eq!(&*cache.read(k).unwrap().unwrap(), &[1, 2, 3]);
    }

    #[test]
    fn unreadable_page_does_not_replace_the_active_window_or_regenerate() {
        let mut g = Mine::new(37);
        assert!(g.shift((HOME.0 + 1, HOME.1)));
        let k = g.cache.recent[0];
        g.cache.spill().unwrap();
        let Stored::Disk(file) = &g.cache.pages[&k] else {
            panic!()
        };
        let path = file.to_path_buf();
        let data = fs::read(&path).unwrap();
        fs::write(&path, [0; 3]).unwrap();
        let origin = g.origin;
        let cells = g.world.cells.clone();
        assert!(!g.shift(HOME));
        assert_eq!(g.origin, origin);
        assert_eq!(g.world.cells, cells);
        assert_eq!(g.cache.keys().count(), 9);
        fs::write(path, data).unwrap();
        assert!(g.shift(HOME));
    }
}
