mod error;

use crate::message::{Scope, Slot};
use crate::{RawMessage, ReadError, Tag};
pub use error::GroupTableError;
use layout::Layout;
use std::fmt;
use std::marker::PhantomData;
use std::sync::OnceLock;

/// The structure of a repeating group.
///
/// Codegen emits these as `const` items. Tables built at runtime are
/// [`OwnedGroupTable`]s.
#[derive(Clone, Copy, Debug)]
pub struct GroupTable<'a> {
    count_tag: Tag,
    delimiter: Tag,
    members: &'a [Tag],
    nested: &'a [GroupTable<'a>],
}

impl<'a> GroupTable<'a> {
    /// A group counted by `count_tag`, whose instances start with
    /// `delimiter` and directly contain `members`.
    ///
    /// # Panics
    ///
    /// If `members` is not sorted and free of duplicates, or does not
    /// include the delimiter and every nested count tag. In a `const`,
    /// this is a compile error.
    pub const fn new(
        count_tag: Tag,
        delimiter: Tag,
        members: &'a [Tag],
        nested: &'a [GroupTable<'a>],
    ) -> Self {
        assert!(
            is_sorted_set(members),
            "group members must be sorted and unique"
        );
        assert!(
            contains(members, delimiter),
            "group members must include the delimiter"
        );
        let mut index = 0;
        while index < nested.len() {
            assert!(
                contains(members, nested[index].count_tag),
                "group members must include every nested count tag"
            );
            index += 1;
        }
        Self {
            count_tag,
            delimiter,
            members,
            nested,
        }
    }

    /// Whether `tag` is that of the count field.
    pub(crate) fn is_counted_by(&self, tag: Tag) -> bool {
        self.count_tag == tag
    }
}

/// A group table the walker can follow, a [`GroupTable`] or an
/// [`OwnedGroupTable`].
///
/// Sealed: only this crate implements it.
pub trait GroupLayout: Layout {}

mod layout {
    use crate::Tag;

    /// What the walker asks of a group table.
    pub trait Layout {
        fn count_tag(&self) -> Tag;
        fn delimiter(&self) -> Tag;
        fn is_member(&self, tag: Tag) -> bool;
        fn nested_counted_by(&self, tag: Tag) -> Option<&Self>;
    }
}

/// A [`GroupTable`] that owns its tags, built at runtime.
#[derive(Clone, Debug)]
pub struct OwnedGroupTable {
    count_tag: Tag,
    delimiter: Tag,
    members: Vec<Tag>,
    nested: Vec<OwnedGroupTable>,
}

impl OwnedGroupTable {
    /// A group counted by `count_tag`, whose instances start with
    /// `delimiter` and directly contain `members`.
    ///
    /// Fails where [`GroupTable::new`] panics.
    pub fn new(
        count_tag: Tag,
        delimiter: Tag,
        members: Vec<Tag>,
        nested: Vec<OwnedGroupTable>,
    ) -> Result<Self, GroupTableError> {
        if !is_sorted_set(&members) {
            return Err(GroupTableError::UnsortedMembers);
        }
        if !contains(&members, delimiter) {
            return Err(GroupTableError::DelimiterNotMember { delimiter });
        }
        if let Some(nested) = nested
            .iter()
            .find(|nested| !contains(&members, nested.count_tag))
        {
            return Err(GroupTableError::NestedCountNotMember {
                count_tag: nested.count_tag,
            });
        }
        Ok(Self {
            count_tag,
            delimiter,
            members,
            nested,
        })
    }
}

impl GroupLayout for GroupTable<'_> {}

impl GroupLayout for OwnedGroupTable {}

impl Layout for GroupTable<'_> {
    fn count_tag(&self) -> Tag {
        self.count_tag
    }

    fn delimiter(&self) -> Tag {
        self.delimiter
    }

    fn is_member(&self, tag: Tag) -> bool {
        self.members.binary_search(&tag).is_ok()
    }

    fn nested_counted_by(&self, tag: Tag) -> Option<&Self> {
        self.nested.iter().find(|nested| nested.count_tag == tag)
    }
}

impl Layout for OwnedGroupTable {
    fn count_tag(&self) -> Tag {
        self.count_tag
    }

    fn delimiter(&self) -> Tag {
        self.delimiter
    }

    fn is_member(&self, tag: Tag) -> bool {
        self.members.binary_search(&tag).is_ok()
    }

    fn nested_counted_by(&self, tag: Tag) -> Option<&Self> {
        self.nested.iter().find(|nested| nested.count_tag == tag)
    }
}

/// Every tag the walked scope (a message or a group instance) can contain, at any depth.
#[derive(Clone, Copy, Debug)]
pub struct KnownTags<'a>(&'a [Tag]);

impl<'a> KnownTags<'a> {
    /// # Panics
    ///
    /// If `tags` is not sorted and free of duplicates. In a `const`, this
    /// is a compile error.
    pub const fn new(tags: &'a [Tag]) -> Self {
        assert!(is_sorted_set(tags), "known tags must be sorted and unique");
        Self(tags)
    }

    pub(crate) fn contains(&self, tag: Tag) -> bool {
        self.0.binary_search(&tag).is_ok()
    }
}

/// Known tags merged on first use from lists that are each written once.
///
/// Codegen emits these as `static` items. A message, component or group
/// instance lists its own tags and names the lists of what it includes.
#[derive(Debug)]
pub struct LazyKnownTags {
    own: &'static [Tag],
    parts: &'static [&'static LazyKnownTags],
    merged: OnceLock<Box<[Tag]>>,
}

impl LazyKnownTags {
    /// `own` may be in any order and may repeat a tag of `parts`.
    pub const fn new(own: &'static [Tag], parts: &'static [&'static LazyKnownTags]) -> Self {
        Self {
            own,
            parts,
            merged: OnceLock::new(),
        }
    }

    /// The merged tags.
    ///
    /// The first call builds them. Every later call returns the same list.
    pub fn get(&'static self) -> KnownTags<'static> {
        KnownTags(self.merged.get_or_init(|| {
            let mut tags = Vec::new();
            self.collect(&mut tags);
            tags.sort_unstable();
            tags.dedup();
            tags.into_boxed_slice()
        }))
    }

    fn collect(&self, tags: &mut Vec<Tag>) {
        tags.extend_from_slice(self.own);
        for part in self.parts {
            part.collect(tags);
        }
    }
}

/// What the walker found for one group, without judging it.
#[derive(Clone, Debug)]
pub struct Walk<'a> {
    declared_count: Option<usize>,
    instances: Vec<Scope<'a>>,
    anomalies: Vec<Anomaly>,
}

impl<'a> Walk<'a> {
    /// The group's NumInGroup value, or `None` if it is not a count.
    pub fn declared_count(&self) -> Option<usize> {
        self.declared_count
    }

    /// The instances found, in wire order.
    pub fn instances(&self) -> &[Scope<'a>] {
        &self.instances
    }

    /// How the group departs from its table; empty when it is well formed.
    pub fn anomalies(&self) -> &[Anomaly] {
        &self.anomalies
    }
}

/// A way a group on the wire departs from its table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Anomaly {
    /// The NumInGroup value is not a non-negative integer.
    InvalidCount,
    /// An instance starts with `tag` instead of the delimiter.
    MissingDelimiter { tag: Tag },
    /// The NumInGroup value disagrees with the instances found.
    CountMismatch { declared: usize, found: usize },
}

/// A well-formed repeating group's instances, in wire order.
#[derive(Clone, Debug)]
pub struct Group<'a> {
    instances: Vec<Scope<'a>>,
}

impl<'a> Group<'a> {
    /// The number of instances.
    pub fn len(&self) -> usize {
        self.instances.len()
    }

    /// Whether the group has no instances, as with a count of zero.
    pub fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }

    /// The instances, in wire order.
    pub fn iter(&self) -> impl Iterator<Item = Scope<'a>> {
        self.instances.iter().copied()
    }
}

/// A group's instances.
///
/// This is a type wrapping the instance's [`Scope`],
/// such as a generated instance type.
///
/// An absent group has no instances, the same as a count of zero.
pub struct Instances<'a, T> {
    instances: Vec<Scope<'a>>,
    /// Whether the group's count field is in the message.
    pub(crate) is_present: bool,
    instance: PhantomData<fn() -> T>,
}

impl<T> Instances<'_, T> {
    /// The number of instances.
    pub fn len(&self) -> usize {
        self.instances.len()
    }

    /// Whether there are no instances.
    pub fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }
}

impl<'a, T: From<Scope<'a>>> Instances<'a, T> {
    /// The instance at `index`, in wire order.
    pub fn get(&self, index: usize) -> Option<T> {
        self.instances.get(index).copied().map(T::from)
    }

    /// The instances, in wire order.
    pub fn iter(&self) -> Iter<'_, 'a, T> {
        Iter {
            scopes: self.instances.iter(),
            instance: PhantomData,
        }
    }
}

impl<'a, T> From<Option<Group<'a>>> for Instances<'a, T> {
    fn from(group: Option<Group<'a>>) -> Self {
        Self {
            is_present: group.is_some(),
            instances: group.map(|group| group.instances).unwrap_or_default(),
            instance: PhantomData,
        }
    }
}

impl<T> Default for Instances<'_, T> {
    fn default() -> Self {
        Self {
            instances: Vec::new(),
            is_present: false,
            instance: PhantomData,
        }
    }
}

impl<T> Clone for Instances<'_, T> {
    fn clone(&self) -> Self {
        Self {
            instances: self.instances.clone(),
            is_present: self.is_present,
            instance: PhantomData,
        }
    }
}

impl<T> fmt::Debug for Instances<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(&self.instances).finish()
    }
}

impl<'i, 'a, T: From<Scope<'a>>> IntoIterator for &'i Instances<'a, T> {
    type Item = T;
    type IntoIter = Iter<'i, 'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// An iterator over a group's instances, each read through `T`.
pub struct Iter<'i, 'a, T> {
    scopes: std::slice::Iter<'i, Scope<'a>>,
    instance: PhantomData<fn() -> T>,
}

impl<'a, T: From<Scope<'a>>> Iterator for Iter<'_, 'a, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.scopes.next().copied().map(T::from)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.scopes.size_hint()
    }
}

impl<'a, T: From<Scope<'a>>> ExactSizeIterator for Iter<'_, 'a, T> {}

impl RawMessage {
    /// The group `table` describes, read from the whole frame.
    pub fn get_group(
        &self,
        table: &impl GroupLayout,
        known: &KnownTags<'_>,
    ) -> Result<Option<Group<'_>>, ReadError> {
        self.scope().get_group(table, known)
    }
}

impl<'a> Scope<'a> {
    /// Walks the group `table` describes, or `None` if its count field is
    /// not in this scope.
    ///
    /// An instance starts at the delimiter, or wherever one of its tags
    /// repeats. A tag the message does not know stays in its instance; any
    /// other tag outside the table, or CheckSum, ends the group. Nothing is
    /// rejected, and malformed groups are reported as anomalies.
    pub fn walk_group(&self, table: &impl GroupLayout, known: &KnownTags<'_>) -> Option<Walk<'a>> {
        let (count_slot, _) = self.find(table.count_tag(), self.start())?;
        Some(walk(self, count_slot, table, known).0)
    }

    /// The slot after the group `table` describes, whose count field is at `count_slot`.
    pub(crate) fn group_end(
        &self,
        count_slot: Slot,
        table: &impl GroupLayout,
        known: &KnownTags<'_>,
    ) -> Slot {
        walk(self, count_slot, table, known).1
    }

    /// The group `table` describes, or `Ok(None)` if its count field is
    /// absent.
    ///
    /// A group malformed in any way is an error on the count tag. A count of
    /// zero is an empty group.
    pub fn get_group(
        &self,
        table: &impl GroupLayout,
        known: &KnownTags<'_>,
    ) -> Result<Option<Group<'a>>, ReadError> {
        let Some(walk) = self.walk_group(table, known) else {
            return Ok(None);
        };
        if !walk.anomalies.is_empty() {
            return Err(ReadError::Invalid {
                tag: table.count_tag(),
            });
        }
        Ok(Some(Group {
            instances: walk.instances,
        }))
    }
}

/// Walks the group whose count field sits at `count_slot`, returning what
/// it found and the slot where the group ends.
fn walk<'a, L: GroupLayout>(
    scope: &Scope<'a>,
    count_slot: Slot,
    table: &L,
    known: &KnownTags<'_>,
) -> (Walk<'a>, Slot) {
    let declared_count = parse_count(scope.value_at(count_slot));
    let mut anomalies = Vec::new();
    if declared_count.is_none() {
        anomalies.push(Anomaly::InvalidCount);
    }

    let mut instances = Vec::new();
    let mut instance_start = None;
    let mut seen = Vec::new();
    let mut slot = count_slot.next();
    while slot < scope.end() {
        let tag = scope.tag_at(slot);
        // CheckSum closes every frame, so it always ends a group.
        if tag == Tag::CHECK_SUM {
            break;
        }
        if table.is_member(tag) {
            if instance_start.is_none() || seen.contains(&tag) {
                if let Some(start) = instance_start {
                    instances.push(scope.narrow(start, slot));
                }
                if tag != table.delimiter() {
                    anomalies.push(Anomaly::MissingDelimiter { tag });
                }
                instance_start = Some(slot);
                seen.clear();
            }
            seen.push(tag);
            slot = match table.nested_counted_by(tag) {
                Some(nested) => walk(scope, slot, nested, known).1,
                None => slot.next(),
            };
        } else if known.contains(tag) {
            break;
        } else {
            slot = slot.next();
        }
    }
    if let Some(start) = instance_start {
        instances.push(scope.narrow(start, slot));
    }

    if let Some(declared) = declared_count
        && declared != instances.len()
    {
        anomalies.push(Anomaly::CountMismatch {
            declared,
            found: instances.len(),
        });
    }

    let walk = Walk {
        declared_count,
        instances,
        anomalies,
    };
    (walk, slot)
}

/// Parses a NumInGroup value, which must be a non-negative integer.
fn parse_count(value: &[u8]) -> Option<usize> {
    std::str::from_utf8(value).ok()?.parse().ok()
}

/// Whether `tags` is strictly increasing.
const fn is_sorted_set(tags: &[Tag]) -> bool {
    let mut index = 1;
    while index < tags.len() {
        if tags[index - 1].0 >= tags[index].0 {
            return false;
        }
        index += 1;
    }
    true
}

/// Whether `tags` contains `tag`.
const fn contains(tags: &[Tag], tag: Tag) -> bool {
    let mut index = 0;
    while index < tags.len() {
        if tags[index].0 == tag.0 {
            return true;
        }
        index += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::construct_valid_frame;
    use crate::{RawMessage, Tokenizer};
    use bytes::Bytes;

    const NO_PARTY_SUB_IDS: GroupTable<'static> =
        GroupTable::new(Tag(802), Tag(523), &[Tag(523), Tag(803)], &[]);

    const NO_PARTY_IDS: GroupTable<'static> = GroupTable::new(
        Tag(453),
        Tag(448),
        &[Tag(447), Tag(448), Tag(452), Tag(802)],
        &[NO_PARTY_SUB_IDS],
    );

    const KNOWN: KnownTags<'static> = KnownTags::new(&[
        Tag(11),
        Tag(35),
        Tag(54),
        Tag(447),
        Tag(448),
        Tag(452),
        Tag(453),
        Tag(523),
        Tag(802),
        Tag(803),
    ]);

    /// A FIX.4.4 frame around the `|`-delimited `body`.
    fn message(body: &str) -> RawMessage {
        let frame = construct_valid_frame("FIX.4.4", body);
        Tokenizer::default().tokenize(Bytes::from(frame)).unwrap()
    }

    fn walk_parties(message: &RawMessage) -> Walk<'_> {
        message.scope().walk_group(&NO_PARTY_IDS, &KNOWN).unwrap()
    }

    fn text<'a>(scope: &Scope<'a>, tag: u32) -> Option<&'a str> {
        scope.get_str(Tag(tag)).unwrap()
    }

    mod structure {
        use super::*;

        #[test]
        fn an_absent_group_walks_to_nothing() {
            let message = message("35=D|11=X|54=1|");
            assert!(message.scope().walk_group(&NO_PARTY_IDS, &KNOWN).is_none());
        }

        #[test]
        fn finds_each_instance() {
            let message = message("35=D|453=2|448=AL|452=1|448=BOB|452=3|54=1|");
            let walk = walk_parties(&message);

            assert_eq!(walk.declared_count(), Some(2));
            assert!(walk.anomalies().is_empty());
            let [first, second] = walk.instances() else {
                panic!("expected two instances");
            };
            assert_eq!(
                (text(first, 448), text(first, 452)),
                (Some("AL"), Some("1"))
            );
            assert_eq!(
                (text(second, 448), text(second, 452)),
                (Some("BOB"), Some("3"))
            );
            assert_eq!(text(second, 54), None);
        }

        #[test]
        fn a_missing_optional_field_does_not_read_the_next_instance() {
            let message = message("35=D|453=2|448=AL|448=BOB|452=3|54=1|");
            let walk = walk_parties(&message);

            assert_eq!(text(&walk.instances()[0], 452), None);
        }

        #[test]
        fn a_nested_group_stays_inside_its_instance() {
            let message = message("35=D|453=2|448=AL|802=1|523=S1|452=1|448=BOB|452=3|54=1|");
            let walk = walk_parties(&message);

            assert!(walk.anomalies().is_empty());
            let [first, second] = walk.instances() else {
                panic!("expected two instances");
            };
            assert_eq!(text(first, 452), Some("1"));
            let nested = first.walk_group(&NO_PARTY_SUB_IDS, &KNOWN).unwrap();
            assert_eq!(nested.instances().len(), 1);
            assert_eq!(text(&nested.instances()[0], 523), Some("S1"));
            assert!(second.walk_group(&NO_PARTY_SUB_IDS, &KNOWN).is_none());
        }

        #[test]
        fn a_nested_group_can_be_the_delimiter() {
            const OUTER: GroupTable<'static> = GroupTable::new(
                Tag(453),
                Tag(802),
                &[Tag(452), Tag(802)],
                &[NO_PARTY_SUB_IDS],
            );
            let message = message("35=D|453=2|802=1|523=A|452=1|802=1|523=B|54=1|");
            let walk = message.scope().walk_group(&OUTER, &KNOWN).unwrap();

            assert!(walk.anomalies().is_empty());
            let [first, second] = walk.instances() else {
                panic!("expected two instances");
            };
            assert_eq!((text(first, 523), text(first, 452)), (Some("A"), Some("1")));
            assert_eq!((text(second, 523), text(second, 452)), (Some("B"), None));
        }

        #[test]
        fn an_unknown_tag_stays_in_its_instance() {
            let message = message("35=D|453=2|448=AL|5001=x|452=1|448=BOB|54=1|");
            let walk = walk_parties(&message);

            assert!(walk.anomalies().is_empty());
            let first = &walk.instances()[0];
            assert_eq!(
                (text(first, 5001), text(first, 452)),
                (Some("x"), Some("1"))
            );
        }

        #[test]
        fn check_sum_ends_a_group_at_the_end_of_the_body() {
            let message = message("35=D|453=1|448=AL|");
            let walk = walk_parties(&message);

            assert_eq!(walk.instances().len(), 1);
            assert_eq!(walk.instances()[0].get(Tag(10)), None);
        }

        #[test]
        fn a_zero_count_is_an_empty_group() {
            let message = message("35=D|453=0|54=1|");
            let walk = walk_parties(&message);

            assert_eq!(walk.declared_count(), Some(0));
            assert!(walk.instances().is_empty());
            assert!(walk.anomalies().is_empty());
        }
    }

    mod anomalies {
        use super::*;

        #[test]
        fn an_invalid_count_is_reported() {
            let message = message("35=D|453=x|448=AL|54=1|");
            let walk = walk_parties(&message);

            assert_eq!(walk.declared_count(), None);
            assert_eq!(walk.anomalies(), [Anomaly::InvalidCount]);
            assert_eq!(walk.instances().len(), 1);
        }

        #[test]
        fn a_count_mismatch_is_reported() {
            let message = message("35=D|453=3|448=AL|448=BOB|54=1|");
            let walk = walk_parties(&message);

            assert_eq!(
                walk.anomalies(),
                [Anomaly::CountMismatch {
                    declared: 3,
                    found: 2,
                }]
            );
        }

        #[test]
        fn a_reordered_instance_is_kept_whole() {
            let message = message("35=D|453=1|452=1|448=AL|54=1|");
            let walk = walk_parties(&message);

            assert_eq!(
                walk.anomalies(),
                [Anomaly::MissingDelimiter { tag: Tag(452) }]
            );
            let [instance] = walk.instances() else {
                panic!("expected one instance");
            };
            assert_eq!(
                (text(instance, 452), text(instance, 448)),
                (Some("1"), Some("AL"))
            );
        }

        #[test]
        fn a_repeated_tag_starts_a_new_instance() {
            let message = message("35=D|453=2|448=AL|452=1|452=3|54=1|");
            let walk = walk_parties(&message);

            assert_eq!(
                walk.anomalies(),
                [Anomaly::MissingDelimiter { tag: Tag(452) }]
            );
            let [first, second] = walk.instances() else {
                panic!("expected two instances");
            };
            assert_eq!(text(first, 452), Some("1"));
            assert_eq!((text(second, 452), text(second, 448)), (Some("3"), None));
        }
    }

    mod contract {
        use super::*;

        #[test]
        fn an_absent_group_is_none() {
            let message = message("35=D|11=X|54=1|");
            assert!(matches!(message.get_group(&NO_PARTY_IDS, &KNOWN), Ok(None)));
        }

        #[test]
        fn a_well_formed_group_reads_its_instances() {
            let message = message("35=D|453=2|448=AL|452=1|448=BOB|54=1|");
            let group = message.get_group(&NO_PARTY_IDS, &KNOWN).unwrap().unwrap();

            assert_eq!(group.len(), 2);
            let parties: Vec<(Option<&str>, Option<&str>)> = group
                .iter()
                .map(|instance| (text(&instance, 448), text(&instance, 452)))
                .collect();
            assert_eq!(parties, [(Some("AL"), Some("1")), (Some("BOB"), None)]);
        }

        #[test]
        fn a_zero_count_is_an_empty_group() {
            let message = message("35=D|453=0|54=1|");
            let group = message.get_group(&NO_PARTY_IDS, &KNOWN).unwrap().unwrap();

            assert!(group.is_empty());
        }

        #[test]
        fn any_anomaly_is_an_error_on_the_count_tag() {
            let malformed = [
                "35=D|453=x|448=AL|54=1|",
                "35=D|453=3|448=AL|448=BOB|54=1|",
                "35=D|453=1|452=1|448=AL|54=1|",
            ];
            for body in malformed {
                let message = message(body);
                assert_eq!(
                    message.get_group(&NO_PARTY_IDS, &KNOWN).unwrap_err(),
                    ReadError::Invalid { tag: Tag(453) },
                    "{body}"
                );
            }
        }

        #[test]
        fn a_nested_group_is_read_from_its_instance() {
            let message = message("35=D|453=1|448=AL|802=2|523=S1|523=S2|54=1|");
            let group = message.get_group(&NO_PARTY_IDS, &KNOWN).unwrap().unwrap();
            let instance = group.iter().next().unwrap();
            let nested = instance
                .get_group(&NO_PARTY_SUB_IDS, &KNOWN)
                .unwrap()
                .unwrap();

            let sub_ids: Vec<Option<&str>> = nested.iter().map(|sub| text(&sub, 523)).collect();
            assert_eq!(sub_ids, [Some("S1"), Some("S2")]);
        }
    }

    mod instances {
        use super::*;

        /// An instance type as codegen would write it.
        #[derive(Clone, Copy, Debug)]
        struct Party<'a>(Scope<'a>);

        impl<'a> From<Scope<'a>> for Party<'a> {
            fn from(scope: Scope<'a>) -> Self {
                Self(scope)
            }
        }

        impl<'a> Party<'a> {
            fn party_id(&self) -> Option<&'a str> {
                text(&self.0, 448)
            }
        }

        fn parties(message: &RawMessage) -> Instances<'_, Party<'_>> {
            Instances::from(message.get_group(&NO_PARTY_IDS, &KNOWN).unwrap())
        }

        #[test]
        fn reads_each_instance_through_its_type() {
            let message = message("35=D|453=2|448=AL|448=BOB|54=1|");
            let parties = parties(&message);

            assert_eq!(parties.len(), 2);
            let ids: Vec<Option<&str>> = parties.iter().map(|party| party.party_id()).collect();
            assert_eq!(ids, [Some("AL"), Some("BOB")]);
        }

        #[test]
        fn an_absent_group_has_no_instances() {
            let message = message("35=D|11=X|54=1|");
            let parties = parties(&message);

            assert!(parties.is_empty());
            assert_eq!(parties.iter().count(), 0);
        }

        #[test]
        fn get_reads_one_instance_by_position() {
            let message = message("35=D|453=2|448=AL|448=BOB|54=1|");
            let parties = parties(&message);

            assert_eq!(parties.get(1).unwrap().party_id(), Some("BOB"));
            assert!(parties.get(2).is_none());
        }

        #[test]
        fn iterates_by_reference() {
            let message = message("35=D|453=2|448=AL|448=BOB|54=1|");
            let parties = parties(&message);

            let mut ids = Vec::new();
            for party in &parties {
                ids.push(party.party_id());
            }
            assert_eq!(ids, [Some("AL"), Some("BOB")]);
        }

        #[test]
        fn the_iterator_knows_its_length() {
            let message = message("35=D|453=2|448=AL|448=BOB|54=1|");
            let parties = parties(&message);

            let mut iter = parties.iter();
            assert_eq!(iter.len(), 2);
            iter.next();
            assert_eq!(iter.len(), 1);
        }

        #[test]
        fn default_is_empty() {
            let parties: Instances<'_, Party<'_>> = Instances::default();
            assert!(parties.is_empty());
        }

        #[test]
        fn a_nested_group_is_read_through_an_instance_scope() {
            let message = message("35=D|453=1|448=AL|802=2|523=S1|523=S2|54=1|");
            let parties = parties(&message);
            let party = parties.get(0).unwrap();

            let sub_ids: Instances<'_, Scope<'_>> =
                Instances::from(party.0.get_group(&NO_PARTY_SUB_IDS, &KNOWN).unwrap());
            let values: Vec<Option<&str>> = sub_ids.iter().map(|sub| text(&sub, 523)).collect();
            assert_eq!(values, [Some("S1"), Some("S2")]);
        }
    }

    mod tables {
        use super::*;

        #[test]
        #[should_panic(expected = "group members must be sorted and unique")]
        fn unsorted_members_are_rejected() {
            GroupTable::new(Tag(453), Tag(448), &[Tag(452), Tag(448)], &[]);
        }

        #[test]
        #[should_panic(expected = "group members must include the delimiter")]
        fn members_without_the_delimiter_are_rejected() {
            GroupTable::new(Tag(453), Tag(448), &[Tag(452)], &[]);
        }

        #[test]
        #[should_panic(expected = "group members must include every nested count tag")]
        fn members_without_a_nested_count_tag_are_rejected() {
            GroupTable::new(Tag(453), Tag(448), &[Tag(448)], &[NO_PARTY_SUB_IDS]);
        }

        #[test]
        #[should_panic(expected = "known tags must be sorted and unique")]
        fn duplicate_known_tags_are_rejected() {
            KnownTags::new(&[Tag(35), Tag(35)]);
        }
    }

    mod lazy {
        use super::*;

        static SUB_IDS: LazyKnownTags = LazyKnownTags::new(&[Tag(523)], &[]);
        static PARTIES: LazyKnownTags =
            LazyKnownTags::new(&[Tag(448), Tag(802), Tag(447)], &[&SUB_IDS]);
        static ORDER: LazyKnownTags =
            LazyKnownTags::new(&[Tag(453), Tag(55), Tag(448)], &[&PARTIES]);

        #[test]
        fn merges_its_own_tags_with_its_parts_at_any_depth() {
            assert_eq!(
                ORDER.get().0,
                [Tag(55), Tag(447), Tag(448), Tag(453), Tag(523), Tag(802)]
            );
        }

        #[test]
        fn every_call_returns_the_same_list() {
            assert!(std::ptr::eq(PARTIES.get().0, PARTIES.get().0));
        }
    }

    mod owned {
        use super::*;

        fn owned(
            count_tag: u32,
            delimiter: u32,
            members: &[u32],
            nested: Vec<OwnedGroupTable>,
        ) -> Result<OwnedGroupTable, GroupTableError> {
            let members = members.iter().map(|&tag| Tag(tag)).collect();
            OwnedGroupTable::new(Tag(count_tag), Tag(delimiter), members, nested)
        }

        fn party_sub_ids() -> OwnedGroupTable {
            owned(802, 523, &[523, 803], vec![]).unwrap()
        }

        fn parties() -> OwnedGroupTable {
            owned(453, 448, &[447, 448, 452, 802], vec![party_sub_ids()]).unwrap()
        }

        #[test]
        fn walks_like_its_const_twin() {
            fn ids<'a>(group: &Group<'a>) -> Vec<Option<&'a str>> {
                group.iter().map(|party| text(&party, 448)).collect()
            }
            let message = message("35=D|453=2|448=AL|802=2|523=S1|523=S2|448=BOB|54=1|");

            let owned = message.get_group(&parties(), &KNOWN).unwrap().unwrap();
            let borrowed = message.get_group(&NO_PARTY_IDS, &KNOWN).unwrap().unwrap();
            assert_eq!(ids(&owned), ids(&borrowed));
            assert_eq!(ids(&owned), [Some("AL"), Some("BOB")]);

            let first = owned.iter().next().unwrap();
            let sub_ids = first.get_group(&party_sub_ids(), &KNOWN).unwrap().unwrap();
            let sub_ids: Vec<Option<&str>> = sub_ids.iter().map(|sub| text(&sub, 523)).collect();
            assert_eq!(sub_ids, [Some("S1"), Some("S2")]);
        }

        #[test]
        fn unsorted_or_duplicate_members_are_an_error() {
            assert_eq!(
                owned(453, 448, &[448, 447], vec![]).unwrap_err(),
                GroupTableError::UnsortedMembers
            );
            assert_eq!(
                owned(453, 448, &[448, 448], vec![]).unwrap_err(),
                GroupTableError::UnsortedMembers
            );
        }

        #[test]
        fn a_delimiter_outside_the_members_is_an_error() {
            assert_eq!(
                owned(453, 448, &[447], vec![]).unwrap_err(),
                GroupTableError::DelimiterNotMember {
                    delimiter: Tag(448)
                }
            );
        }

        #[test]
        fn a_nested_count_tag_outside_the_members_is_an_error() {
            assert_eq!(
                owned(453, 448, &[448], vec![party_sub_ids()]).unwrap_err(),
                GroupTableError::NestedCountNotMember {
                    count_tag: Tag(802)
                }
            );
        }

        #[test]
        fn errors_name_the_broken_rule() {
            assert_eq!(
                GroupTableError::NestedCountNotMember {
                    count_tag: Tag(802)
                }
                .to_string(),
                "group members must include the nested count tag 802"
            );
        }
    }

    mod required {
        use super::*;
        use crate::{Invalid, Required};

        fn parties(message: &RawMessage) -> Result<Instances<'_, Scope<'_>>, Invalid<453>> {
            let group = message.get_group(&NO_PARTY_IDS, &KNOWN).unwrap();
            Ok(Instances::from(group))
        }

        #[test]
        fn an_absent_group_is_missing_with_its_count_tag() {
            let message = message("35=D|54=1|");

            assert_eq!(
                parties(&message).required().unwrap_err(),
                ReadError::Missing { tag: Tag(453) }
            );
        }

        #[test]
        fn a_group_with_a_count_of_zero_is_present() {
            let message = message("35=D|453=0|54=1|");

            assert!(parties(&message).required().unwrap().is_empty());
        }
    }
}
