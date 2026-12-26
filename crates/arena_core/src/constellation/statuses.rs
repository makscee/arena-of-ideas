//! Read-only beat snapshots. Application IDs never change or get reused.
//! Group by ID range, not array offset, so spending the oldest Shield does
//! not force a copy of every application behind it.
use super::Status;
use serde::{Deserialize, Serialize, Serializer};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "Vec<Status>")]
pub struct Statuses {
    // Starting offset in the flat view, then immutable applications.
    chunks: Vec<(usize, Arc<[Status]>)>,
    len: usize,
}

impl Statuses {
    pub(super) fn snapshot<T>(
        items: &[T],
        view: fn(&T) -> &Status,
        previous: Option<&Self>,
    ) -> (Self, u64) {
        let mut bytes = 0;
        let group = |item: &T| view(item).id.0 / 64;
        let mut old = previous.map_or(&[][..], |p| &p.chunks[..]);
        let mut result = Self::default();
        for run in items.chunk_by(|a, b| group(a) == group(b)) {
            let first = view(&run[0]).id;
            while old.first().is_some_and(|(_, chunk)| chunk[0].id < first) {
                old = &old[1..];
            }
            let chunk = match old.first() {
                Some((_, entries))
                    if entries.len() == run.len() && entries.iter().eq(run.iter().map(view)) =>
                {
                    Arc::clone(entries)
                }
                _ => {
                    // New backing storage, including each armed branch.
                    bytes += 16
                        + run
                            .iter()
                            .map(|item| 48 + 4 * view(item).remaining.len() as u64)
                            .sum::<u64>();
                    run.iter().map(view).cloned().collect()
                }
            };
            bytes += 24; // Offset and handle in this beat, even for a reused chunk.
            result.chunks.push((result.len, chunk));
            result.len += run.len();
        }
        (result, bytes)
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Status> + Clone {
        self.chunks.iter().flat_map(|(_, chunk)| chunk.iter())
    }

    pub fn to_vec(&self) -> Vec<Status> {
        self.iter().cloned().collect()
    }
}

impl std::ops::Index<usize> for Statuses {
    type Output = Status;
    fn index(&self, index: usize) -> &Self::Output {
        assert!(index < self.len);
        let i = self.chunks.partition_point(|(start, _)| *start <= index);
        let (start, chunk) = &self.chunks[i - 1];
        &chunk[index - start]
    }
}

impl<'a> IntoIterator for &'a Statuses {
    type Item = &'a Status;
    type IntoIter = Box<dyn DoubleEndedIterator<Item = &'a Status> + 'a>;
    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.iter())
    }
}

impl From<Vec<Status>> for Statuses {
    fn from(entries: Vec<Status>) -> Self {
        Self::snapshot(&entries, |s| s, None).0
    }
}

impl Serialize for Statuses {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constellation::{NodeId, SourceId, StatusId};

    #[test]
    fn unchanged_groups_survive_removal_and_charges_are_isolated() {
        let mut values: Vec<_> = (1..=140)
            .map(|id| Status {
                id: StatusId(id),
                source: SourceId(1),
                bearer: SourceId(2),
                root: NodeId(3),
                charges: 2,
                remaining: vec![NodeId(4)],
            })
            .collect();
        let (before, full) = Statuses::snapshot(&values, |s| s, None);
        values.remove(0);
        values.last_mut().unwrap().charges = 1;
        let (after, cost) = Statuses::snapshot(&values, |s| s, Some(&before));
        assert!(cost < full);
        assert!(Arc::ptr_eq(&before.chunks[1].1, &after.chunks[1].1));
        assert_eq!(before[139].charges, 2);
        for (i, status) in values.iter().enumerate() {
            assert_eq!(&after[i], status);
        }
        let bytes = serde_json::to_vec(&after).unwrap();
        assert_eq!(bytes, serde_json::to_vec(&values).unwrap());
        assert_eq!(serde_json::from_slice::<Statuses>(&bytes).unwrap(), after);
    }
}
