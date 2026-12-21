//! The members of a message, component, group instance, header or trailer.

use refix_dictionary::{Tag, dictionary};

/// The members among `members` that an application gives, in the dictionary's order.
///
/// Three kinds of field are left out, as each is written for the application:
///
/// - the length of a data field, which is written with the data,
/// - a field that framing writes,
/// - a field that a session writes.
pub(crate) fn members_given_by_application<'a>(
    members: impl Iterator<Item = dictionary::Member<'a>>,
) -> Vec<dictionary::Member<'a>> {
    let members: Vec<dictionary::Member<'a>> = members.collect();
    let lengths = length_tags(&members);
    let is_written_elsewhere =
        |tag: Tag| lengths.contains(&tag) || tag.is_framing() || tag.is_session();
    let is_given = |member: &dictionary::Member<'a>| match member {
        dictionary::Member::Field { field, .. } => !is_written_elsewhere(field.tag),
        _ => true,
    };
    members.into_iter().filter(is_given).collect()
}

/// The tags of the fields that count the bytes of a data field among `members`.
fn length_tags(members: &[dictionary::Member<'_>]) -> Vec<Tag> {
    members
        .iter()
        .filter_map(|member| match member {
            dictionary::Member::Field { field, .. } => field.length_tag,
            _ => None,
        })
        .collect()
}
