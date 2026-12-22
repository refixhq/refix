use refix_dictionary::dictionary::Member;
use refix_dictionary::spec::Field;

use super::names::Names;
use crate::conversion::Conversion;
use crate::envelope::Section;
use crate::members::members_given_by_application;

/// A name from another module that the annotations of a constructor use.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Annotation {
    Sequence,
    /// The module, so that a property named `date` or `time` does not hide the type.
    Datetime,
    Decimal,
    Values,
    Unrecognized,
}

/// The constructor a type checker sees on a class with nothing to pass.
///
/// It takes no arguments. A received message is wrapped with `from_raw`.
pub(super) fn emit_empty_constructor() -> String {
    "    if TYPE_CHECKING:\n        def __init__(self) -> None: ...\n".to_owned()
}

/// The constructor a type checker sees on a class built from keywords.
///
/// Every member that an application gives is a keyword, in the order of the declarations, and
/// a required one has no default.
pub(super) fn emit_constructor<'a>(
    members: impl Iterator<Item = Member<'a>>,
    names: &Names,
) -> String {
    emit_constructor_taking(&emit_keywords(members, names))
}

/// The constructor a type checker sees on a message.
///
/// One that `takes_header` has the header as its first keyword, which is never required.
pub(super) fn emit_message_constructor<'a>(
    members: impl Iterator<Item = Member<'a>>,
    takes_header: bool,
    names: &Names,
) -> String {
    let mut keywords = String::new();
    if takes_header {
        let (name, class) = (Section::Header.member_name(), Section::Header.type_name());
        let is_required = false;
        keywords.push_str(&emit_keyword_of(name, class, is_required));
    }
    keywords.push_str(&emit_keywords(members, names));
    emit_constructor_taking(&keywords)
}

/// The constructor a type checker sees on a class that takes `keywords`.
fn emit_constructor_taking(keywords: &str) -> String {
    if keywords.is_empty() {
        return emit_empty_constructor();
    }
    format!(
        "    if TYPE_CHECKING:\n        def __init__(\n            self,\n            *,\n\
         {keywords}        ) -> None: ...\n"
    )
}

/// The keywords of the `members` that an application gives.
fn emit_keywords<'a>(members: impl Iterator<Item = Member<'a>>, names: &Names) -> String {
    let given = members_given_by_application(members).into_iter();
    given.map(|member| emit_keyword(member, names)).collect()
}

/// The keyword that `member` is built from.
fn emit_keyword(member: Member<'_>, names: &Names) -> String {
    let (name, annotation, is_required) = match member {
        Member::Field { field, is_required } => {
            let (annotation, _) = field_annotation(field, names);
            (names.property(field), annotation, is_required)
        }
        Member::Group(group) => {
            let annotation = format!("Sequence[{}]", names.group_class(group));
            (names.group_property(group), annotation, group.is_required())
        }
        Member::Component(component) => {
            let name = names.component_property(component);
            (name, component.name().to_owned(), component.is_required())
        }
    };
    emit_keyword_of(name, &annotation, is_required)
}

/// The keyword `name` that takes `annotation`, with a default unless it `is_required`.
fn emit_keyword_of(name: &str, annotation: &str, is_required: bool) -> String {
    let default = if is_required { "" } else { " | None = None" };
    format!("            {name}: {annotation}{default},\n")
}

/// What a keyword for `field` takes, and the names from other modules that saying so uses.
pub(super) fn field_annotation(field: &Field, names: &Names) -> (String, &'static [Annotation]) {
    let enum_class = || names.enum_class(field);
    match Conversion::of(field) {
        Conversion::Str => ("str".to_owned(), &[]),
        Conversion::Int | Conversion::Uint => ("int".to_owned(), &[]),
        Conversion::Bool => ("bool".to_owned(), &[]),
        Conversion::Decimal => ("Decimal | int".to_owned(), &[Annotation::Decimal]),
        Conversion::Date => ("datetime.date".to_owned(), &[Annotation::Datetime]),
        Conversion::MonthYear => ("values.MonthYear".to_owned(), &[Annotation::Values]),
        Conversion::Time => (
            "datetime.time | values.Time".to_owned(),
            &[Annotation::Datetime, Annotation::Values],
        ),
        Conversion::UtcTimestamp => (
            "datetime.datetime | values.UtcTimestamp".to_owned(),
            &[Annotation::Datetime, Annotation::Values],
        ),
        Conversion::StrEnum => (
            format!("{} | Unrecognized[str]", enum_class()),
            &[Annotation::Unrecognized],
        ),
        Conversion::IntEnum => (
            format!("{} | Unrecognized[int]", enum_class()),
            &[Annotation::Unrecognized],
        ),
        Conversion::MultipleValues => (
            format!("Sequence[{} | Unrecognized[str]]", enum_class()),
            &[Annotation::Sequence, Annotation::Unrecognized],
        ),
        // A `str` is a sequence of `str` to a type checker, and the runtime refuses it.
        Conversion::MultipleStr => ("list[str] | tuple[str, ...]".to_owned(), &[]),
        Conversion::Bytes | Conversion::Raw => ("bytes".to_owned(), &[]),
    }
}
