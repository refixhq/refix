use refix_dictionary::dictionary;
use refix_dictionary::spec::Field;

use super::names::Names;
use super::naming::nanos_declaration;
use crate::conversion::Conversion;

/// The declarations of a message, component or group instance.
///
/// The first one in a group instance is the field its instances start with.
/// A component with fields is read through a view.
pub(super) fn emit_declarations<'a>(
    members: impl Iterator<Item = dictionary::Member<'a>>,
    names: &Names,
) -> String {
    members
        .map(|member| match member {
            dictionary::Member::Field { field, is_required } => {
                emit_field(field, is_required, names)
            }
            dictionary::Member::Group(group) => emit_group(group, names),
            dictionary::Member::Component(component) => emit_view(component, names),
        })
        .collect()
}

/// The declaration reading a component as a view.
fn emit_view(component: dictionary::Component<'_>, names: &Names) -> String {
    let name = names.component_property(component);
    format!("    {name} = fields.View({})\n", component.name())
}

/// The declaration reading `field`, followed by the one reading its
/// nanoseconds where Python holds the value only to the microsecond.
fn emit_field(field: &Field, is_required: bool, names: &Names) -> String {
    let name = names.property(field);
    let tag = field.tag;
    let (class, enum_class) = match Conversion::of(field) {
        Conversion::Str => ("Str", None),
        Conversion::Int => ("Int", None),
        Conversion::Uint => ("Uint", None),
        Conversion::Bool => ("Bool", None),
        Conversion::Decimal => ("Decimal", None),
        Conversion::Date => ("Date", None),
        Conversion::MonthYear => ("MonthYear", None),
        Conversion::Time => ("Time", None),
        Conversion::UtcTimestamp => ("UtcTimestamp", None),
        Conversion::StrEnum => ("Str", Some(names.enum_class(field))),
        Conversion::IntEnum => ("Int", Some(names.enum_class(field))),
        Conversion::MultipleValues => ("MultipleValues", Some(names.enum_class(field))),
        Conversion::MultipleStr => ("MultipleValues", None),
        Conversion::Bytes | Conversion::Raw => ("Bytes", None),
    };
    let required = required_argument(is_required);
    let line = match (enum_class, field.length_tag) {
        (Some(enum_class), _) => {
            format!("    {name} = fields.{class}({tag}, {enum_class}{required})\n")
        }
        // A data field names the field that counts its bytes, which is written with it.
        (None, Some(length)) => {
            format!(
                "    {name} = fields.{class}({tag}, length={}{required})\n",
                length.0
            )
        }
        (None, None) => format!("    {name} = fields.{class}({tag}{required})\n"),
    };
    match nanos_declaration(field) {
        Some(class) => {
            let nanos = names.nanos_property(field);
            format!("{line}    {nanos} = fields.{class}({tag}{required})\n")
        }
        None => line,
    }
}

/// The declaration reading the instances of `group`.
///
/// It names the group's class without a path, as the class is in the module
/// or in the body the declaration is in.
fn emit_group(group: dictionary::Group<'_>, names: &Names) -> String {
    let name = names.group_property(group);
    let count_tag = group.count_field().tag;
    let class = names.group_class(group);
    let required = required_argument(group.is_required());
    format!("    {name} = fields.Group({count_tag}, {class}{required})\n")
}

/// The keyword marking a declaration as required, or nothing when optional.
fn required_argument(is_required: bool) -> &'static str {
    if is_required { ", required=True" } else { "" }
}
