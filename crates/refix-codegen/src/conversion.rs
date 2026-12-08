use refix_dictionary::Dictionary;
use refix_dictionary::spec::{DataType, Field};

use crate::Warning;
use crate::flat;

/// How generated code reads a field's value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Conversion {
    /// Text, with `get_str`.
    Str,
    /// An integer, with `get_int`.
    Int,
    /// A non-negative integer, with `get_uint`.
    Uint,
    /// `Y` or `N`, with `get_bool`.
    Bool,
    /// A decimal, with `get_decimal`.
    Decimal,
    /// A date, with `get_date`.
    Date,
    /// A month and year, with `get_month_year`.
    MonthYear,
    /// A time of day, with `get_time`.
    Time,
    /// An instant in UTC, with `get_utc_timestamp`.
    UtcTimestamp,
    /// An enum over text, with `get_str`.
    StrEnum,
    /// An enum over integers, with `get_int`.
    IntEnum,
    /// Space-separated enum values, with `get_multiple_values`.
    MultipleValues,
    /// Space-separated text values, with `get_multiple_values`.
    MultipleStr,
    /// Bytes as the type declares them, with `get`.
    Bytes,
    /// The bytes, under a `_raw` name.
    Raw,
}

impl Conversion {
    /// The conversion for `field`. Listed values take precedence over the type,
    /// but a BOOLEAN reads as `bool` whatever it lists.
    pub(crate) fn of(field: &Field) -> Self {
        let data_type = &field.data_type;
        if !field.values.is_empty() && *data_type != DataType::Boolean {
            return if data_type.is_multiple_value() {
                Self::MultipleValues
            } else if data_type.is_int_based() {
                Self::IntEnum
            } else {
                Self::StrEnum
            };
        }
        match data_type {
            DataType::String
            | DataType::Char
            | DataType::Currency
            | DataType::Exchange
            | DataType::Country
            | DataType::Language
            | DataType::Xid
            | DataType::XidRef => Self::Str,
            _ if data_type.is_multiple_value() => Self::MultipleStr,
            DataType::Length | DataType::NumInGroup | DataType::SeqNum => Self::Uint,
            _ if data_type.is_int_based() => Self::Int,
            DataType::Boolean => Self::Bool,
            _ if data_type.is_float_based() => Self::Decimal,
            DataType::UtcDateOnly | DataType::LocalMktDate => Self::Date,
            DataType::MonthYear => Self::MonthYear,
            DataType::UtcTimeOnly | DataType::LocalMktTime => Self::Time,
            DataType::UtcTimestamp => Self::UtcTimestamp,
            DataType::Data | DataType::XmlData => Self::Bytes,
            _ => Self::Raw,
        }
    }

    /// Whether the value reads through a generated enum.
    pub(crate) const fn is_enum(self) -> bool {
        matches!(self, Self::StrEnum | Self::IntEnum | Self::MultipleValues)
    }
}

/// A warning for each field an accessor generated from `dictionary` reads raw,
/// in the dictionary's order.
pub(crate) fn unclaimed_types(dictionary: &Dictionary) -> impl Iterator<Item = Warning> + '_ {
    dictionary
        .fields()
        .iter()
        .filter(|field| Conversion::of(field) == Conversion::Raw)
        .filter(|field| reads(dictionary, |read| read.tag == field.tag))
        .map(|field| Warning::UnclaimedType {
            field: field.name.clone(),
            data_type: field.data_type.clone(),
        })
}

/// Whether an accessor generated from `dictionary` reads a `wanted` field.
fn reads(dictionary: &Dictionary, wanted: impl Fn(&Field) -> bool + Copy) -> bool {
    reads_in(
        flat::members(dictionary.header()).chain(flat::members(dictionary.trailer())),
        wanted,
    ) || dictionary
        .messages()
        .any(|message| reads_in(flat::members(message.members()), wanted))
}

/// Whether an accessor generated for `members` reads a `wanted` field, inside
/// group instances too.
fn reads_in<'a>(
    mut members: impl Iterator<Item = flat::Member<'a>>,
    wanted: impl Fn(&Field) -> bool + Copy,
) -> bool {
    members.any(|member| match member {
        flat::Member::Field { field, .. } => wanted(field),
        flat::Member::Group(group) => reads_in(flat::members(group.members()), wanted),
    })
}

#[cfg(test)]
mod tests {
    use super::Conversion;
    use refix_dictionary::Tag;
    use refix_dictionary::spec::{DataType, EnumValue, Field};

    fn field(data_type: DataType) -> Field {
        Field {
            name: "Field".to_owned(),
            tag: Tag(1),
            data_type,
            length_tag: None,
            values: vec![],
        }
    }

    fn with_values(data_type: DataType) -> Field {
        let mut field = field(data_type);
        field.values = vec![EnumValue {
            value: "1".to_owned(),
            description: "ONE".to_owned(),
        }];
        field
    }

    #[test]
    fn strings_chars_and_their_subtypes_read_as_text() {
        for data_type in [
            DataType::String,
            DataType::Char,
            DataType::Currency,
            DataType::Exchange,
            DataType::Country,
            DataType::Language,
            DataType::Xid,
            DataType::XidRef,
        ] {
            assert_eq!(
                Conversion::of(&field(data_type.clone())),
                Conversion::Str,
                "{data_type:?}"
            );
        }
    }

    #[test]
    fn int_based_types_read_as_integers() {
        assert_eq!(Conversion::of(&field(DataType::Int)), Conversion::Int);
        assert_eq!(Conversion::of(&field(DataType::TagNum)), Conversion::Int);
    }

    #[test]
    fn counts_lengths_and_sequence_numbers_read_as_unsigned_integers() {
        for data_type in [DataType::Length, DataType::NumInGroup, DataType::SeqNum] {
            assert_eq!(
                Conversion::of(&field(data_type.clone())),
                Conversion::Uint,
                "{data_type:?}"
            );
        }
    }

    #[test]
    fn booleans_read_as_bools() {
        assert_eq!(Conversion::of(&field(DataType::Boolean)), Conversion::Bool);
    }

    #[test]
    fn a_boolean_reads_as_a_bool_whatever_it_lists() {
        assert_eq!(
            Conversion::of(&with_values(DataType::Boolean)),
            Conversion::Bool
        );
    }

    #[test]
    fn the_float_family_reads_as_decimals() {
        for data_type in [
            DataType::Float,
            DataType::Qty,
            DataType::Price,
            DataType::PriceOffset,
            DataType::Amt,
            DataType::Percentage,
        ] {
            assert_eq!(
                Conversion::of(&field(data_type.clone())),
                Conversion::Decimal,
                "{data_type:?}"
            );
        }
    }

    #[test]
    fn the_date_types_read_as_dates() {
        assert_eq!(
            Conversion::of(&field(DataType::UtcDateOnly)),
            Conversion::Date
        );
        assert_eq!(
            Conversion::of(&field(DataType::LocalMktDate)),
            Conversion::Date
        );
    }

    #[test]
    fn month_year_reads_as_a_month_year() {
        assert_eq!(
            Conversion::of(&field(DataType::MonthYear)),
            Conversion::MonthYear
        );
    }

    #[test]
    fn the_time_types_read_as_times() {
        assert_eq!(
            Conversion::of(&field(DataType::UtcTimeOnly)),
            Conversion::Time
        );
        assert_eq!(
            Conversion::of(&field(DataType::LocalMktTime)),
            Conversion::Time
        );
    }

    #[test]
    fn a_utc_timestamp_reads_as_a_utc_timestamp() {
        assert_eq!(
            Conversion::of(&field(DataType::UtcTimestamp)),
            Conversion::UtcTimestamp
        );
    }

    #[test]
    fn data_and_xml_data_read_as_bytes() {
        assert_eq!(Conversion::of(&field(DataType::Data)), Conversion::Bytes);
        assert_eq!(Conversion::of(&field(DataType::XmlData)), Conversion::Bytes);
    }

    #[test]
    fn listed_values_read_through_an_enum() {
        assert_eq!(
            Conversion::of(&with_values(DataType::Char)),
            Conversion::StrEnum
        );
        assert_eq!(
            Conversion::of(&with_values(DataType::Int)),
            Conversion::IntEnum
        );
        assert_eq!(
            Conversion::of(&with_values(DataType::MultipleStringValue)),
            Conversion::MultipleValues
        );
    }

    #[test]
    fn multiple_values_without_a_list_read_as_text_values() {
        assert_eq!(
            Conversion::of(&field(DataType::MultipleCharValue)),
            Conversion::MultipleStr
        );
        assert_eq!(
            Conversion::of(&field(DataType::MultipleStringValue)),
            Conversion::MultipleStr
        );
    }

    #[test]
    fn other_types_read_raw() {
        assert_eq!(
            Conversion::of(&field(DataType::TzTimestamp)),
            Conversion::Raw
        );
        assert_eq!(
            Conversion::of(&field(DataType::Other("CUSTOM".to_owned()))),
            Conversion::Raw
        );
    }

    #[test]
    fn only_enum_conversions_are_enums() {
        assert!(Conversion::StrEnum.is_enum());
        assert!(Conversion::IntEnum.is_enum());
        assert!(Conversion::MultipleValues.is_enum());
        assert!(!Conversion::Str.is_enum());
        assert!(!Conversion::MultipleStr.is_enum());
        assert!(!Conversion::Int.is_enum());
        assert!(!Conversion::Bool.is_enum());
        assert!(!Conversion::Decimal.is_enum());
        assert!(!Conversion::Date.is_enum());
        assert!(!Conversion::MonthYear.is_enum());
        assert!(!Conversion::Time.is_enum());
        assert!(!Conversion::UtcTimestamp.is_enum());
        assert!(!Conversion::Bytes.is_enum());
        assert!(!Conversion::Raw.is_enum());
    }
}
