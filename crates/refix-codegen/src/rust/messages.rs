use refix_dictionary::spec::Field;
use refix_dictionary::{MemberContext, dictionary};

use super::components::emit_component_accessor;
use super::docs::{code, member_docs, plain};
use super::groups::{KNOWN_TAGS, emit_group, emit_group_accessor, emit_known_tags};
use super::layout::indent;
use super::names::Names;
use super::views::emit_view_accessor;
use crate::conversion::Conversion;
use crate::envelope::Envelope;
use crate::flat;

/// A message's struct and impl, then the types of the groups it declares.
///
/// It reaches each view the `envelope` has. A message that walks a group
/// holds its known tags, the envelope's included.
pub(super) fn emit_message(
    message: dictionary::Message<'_>,
    envelope: &Envelope,
    names: &Names,
) -> String {
    let mut items = vec![
        emit_message_struct(message),
        emit_message_impl(message, envelope, names),
        emit_message_printing(message),
        emit_message_sending(message),
    ];
    items.extend(message_groups(message).map(|group| emit_group(group, names)));
    items.join("\n")
}

/// Whether a message reads a group, itself or through one of its views.
pub(super) fn walks_groups(message: dictionary::Message<'_>, envelope: &Envelope) -> bool {
    !envelope.with_groups.is_empty()
        || flat::members(message.members()).any(|member| matches!(member, flat::Member::Group(_)))
}

fn emit_message_struct(message: dictionary::Message<'_>) -> String {
    format!(
        "/// The {} (35={}) message.\npub struct {}(RawMessage);\n",
        code(message.name()),
        plain(message.msg_type()),
        message.name()
    )
}

fn emit_message_impl(
    message: dictionary::Message<'_>,
    envelope: &Envelope,
    names: &Names,
) -> String {
    let mut members = vec![format!(
        "    pub const MSG_TYPE: &str = {};\n",
        str_literal(message.msg_type())
    )];
    if walks_groups(message, envelope) {
        members.push(indent(
            &emit_known_tags(message.members(), &envelope.sections, names),
            1,
        ));
    }
    members.extend([
        "    pub fn from_raw(raw: RawMessage) -> Self {\n        Self(raw)\n    }\n".to_owned(),
        "    pub fn raw(&self) -> &RawMessage {\n        &self.0\n    }\n".to_owned(),
    ]);
    for section in &envelope.sections {
        members.push(emit_view_accessor(*section, envelope));
    }
    members.extend(emit_accessors(
        message.members(),
        names,
        Lifetime::Receiver,
        KNOWN_TAGS,
    ));

    format!("impl {} {{\n{}}}\n", message.name(), members.join("\n"))
}

/// `Debug` prints the message's name around its wire form, and `Display`
/// the wire form alone.
fn emit_message_printing(message: dictionary::Message<'_>) -> String {
    let name = message.name();
    format!(
        "impl std::fmt::Debug for {name} {{\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n        write!(f, \"{name}({{}})\", self.0)\n    }}\n}}\n\nimpl std::fmt::Display for {name} {{\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n        std::fmt::Display::fmt(&self.0, f)\n    }}\n}}\n"
    )
}

/// A session can send the message by value, which gives its fields away, and by reference,
/// which lends them.
fn emit_message_sending(message: dictionary::Message<'_>) -> String {
    let name = message.name();
    format!(
        "impl refix_message::Outbound<'static> for {name} {{\n    fn msg_type(&self) -> &'static str {{\n        Self::MSG_TYPE\n    }}\n\n    fn fields(self) -> std::borrow::Cow<'static, RawMessage> {{\n        std::borrow::Cow::Owned(self.0)\n    }}\n}}\n\nimpl<'a> refix_message::Outbound<'a> for &'a {name} {{\n    fn msg_type(&self) -> &'a str {{\n        {name}::MSG_TYPE\n    }}\n\n    fn fields(self) -> std::borrow::Cow<'a, RawMessage> {{\n        std::borrow::Cow::Borrowed(&self.0)\n    }}\n}}\n"
    )
}

/// The groups declared directly in a message.
pub(super) fn message_groups<'a>(
    message: dictionary::Message<'a>,
) -> impl Iterator<Item = dictionary::Group<'a>> {
    flat::members(message.members()).filter_map(|member| match member {
        flat::Member::Group(group) if matches!(group.declared_in(), MemberContext::Message(_)) => {
            Some(group)
        }
        _ => None,
    })
}

/// The lifetime an accessor's borrowed results live for.
#[derive(Clone, Copy)]
pub(super) enum Lifetime {
    /// The receiver's elided lifetime, as a message owns its bytes.
    Receiver,
    /// The wrapped scope's `'a`, as a group instance borrows its bytes.
    Scope,
}

/// The accessors of a message, group instance or view.
///
/// Groups are walked with `known_tags`. A component with fields is reached
/// through its view.
pub(super) fn emit_accessors<'a>(
    members: impl Iterator<Item = dictionary::Member<'a>>,
    names: &Names,
    lifetime: Lifetime,
    known_tags: &str,
) -> Vec<String> {
    members
        .map(|member| match member {
            dictionary::Member::Field { field, is_required } => {
                emit_accessor(field, is_required, names, lifetime)
            }
            dictionary::Member::Group(group) => {
                emit_group_accessor(group, names, lifetime, known_tags)
            }
            dictionary::Member::Component(component) => {
                emit_component_accessor(component, names, lifetime, known_tags)
            }
        })
        .collect()
}

/// The accessor of a field, which returns the value itself where the
/// dictionary requires the field.
///
/// An optional field's error names the tag in its type, so the caller can
/// require the field.
pub(super) fn emit_accessor(
    field: &Field,
    is_required: bool,
    names: &Names,
    lifetime: Lifetime,
) -> String {
    let name = names.accessor(field);
    let tag = field.tag;
    let (reference, type_lifetime) = match lifetime {
        Lifetime::Receiver => ("&", "'_"),
        Lifetime::Scope => ("&'a ", "'a"),
    };

    let conversion = Conversion::of(field);
    let value_type = match conversion {
        Conversion::Str => format!("{reference}str"),
        Conversion::Int => "i64".to_owned(),
        Conversion::Uint => "u64".to_owned(),
        Conversion::Bool => "bool".to_owned(),
        Conversion::Decimal => "Decimal".to_owned(),
        Conversion::Date => "Date".to_owned(),
        Conversion::MonthYear => "MonthYear".to_owned(),
        Conversion::Time => "Time".to_owned(),
        Conversion::UtcTimestamp => "UtcTimestamp".to_owned(),
        Conversion::StrEnum => format!("{}<{type_lifetime}>", names.enum_type(field)),
        Conversion::IntEnum => names.enum_type(field).to_owned(),
        Conversion::MultipleValues => format!(
            "MultipleValues<{type_lifetime}, {}<{type_lifetime}>>",
            names.enum_type(field)
        ),
        Conversion::MultipleStr => format!("MultipleValues<{type_lifetime}, {reference}str>"),
        Conversion::Bytes | Conversion::Raw => format!("{reference}[u8]"),
    };
    let getter = match conversion {
        Conversion::Str | Conversion::StrEnum => "get_str",
        Conversion::Int | Conversion::IntEnum => "get_int",
        Conversion::Uint => "get_uint",
        Conversion::Bool => "get_bool",
        Conversion::Decimal => "get_decimal",
        Conversion::Date => "get_date",
        Conversion::MonthYear => "get_month_year",
        Conversion::Time => "get_time",
        Conversion::UtcTimestamp => "get_utc_timestamp",
        Conversion::MultipleValues | Conversion::MultipleStr => "get_multiple_values",
        Conversion::Bytes | Conversion::Raw => "get",
    };
    // Bytes are read as they are, so that read cannot fail.
    let is_fallible = !matches!(conversion, Conversion::Bytes | Conversion::Raw);
    let read = format!(
        "self.0.{getter}(Tag({tag})){}",
        if is_fallible { "?" } else { "" }
    );
    let classified = match conversion {
        Conversion::StrEnum | Conversion::IntEnum => {
            Some(format!("{}::from_value", names.enum_type(field)))
        }
        _ => None,
    };

    let method = if is_required {
        let value = match &classified {
            Some(classify) => format!("{classify}(value)"),
            None => "value".to_owned(),
        };
        format!(
            "    pub fn {name}(&self) -> Result<{value_type}, ReadError> {{\n        match {read} {{\n            Some(value) => Ok({value}),\n            None => Err(ReadError::Missing {{ tag: Tag({tag}) }}),\n        }}\n    }}\n"
        )
    } else {
        let body = if is_fallible {
            let value = match &classified {
                Some(classify) => format!("value.map({classify})"),
                None => "value".to_owned(),
            };
            format!(
                "match self.0.{getter}(Tag({tag})) {{\n            Ok(value) => Ok({value}),\n            Err(_) => Err(Invalid),\n        }}"
            )
        } else {
            format!("Ok({read})")
        };
        format!(
            "    pub fn {name}(&self) -> Result<Option<{value_type}>, Invalid<{tag}>> {{\n        {body}\n    }}\n"
        )
    };
    let summary = format!("The {} ({tag}) field.", code(&field.name));
    format!("{}{method}", member_docs(&summary, &field.name, name))
}

/// A string literal of `value`, escaping quotes, backslashes and anything outside printable
/// ASCII.
fn str_literal(value: &str) -> String {
    format!("\"{}\"", value.escape_default())
}

#[cfg(test)]
mod tests {
    use super::{Lifetime, emit_accessor, str_literal};
    use crate::rust::names::Names;
    use crate::test_utils::message_with;
    use refix_dictionary::Tag;
    use refix_dictionary::spec::{DataType, EnumValue, Field};

    fn field(name: &str, tag: u32, data_type: DataType) -> Field {
        Field {
            name: name.to_owned(),
            tag: Tag(tag),
            data_type,
            length_tag: None,
            values: vec![],
        }
    }

    fn accessor(field: &Field, lifetime: Lifetime) -> String {
        let dictionary = message_with(vec![field.clone()]);
        emit_accessor(
            field,
            false,
            &Names::new(&dictionary, &mut Vec::new()).unwrap(),
            lifetime,
        )
    }

    /// The accessor of `field` where the dictionary requires it, without its
    /// doc comment.
    fn required(field: &Field) -> String {
        let dictionary = message_with(vec![field.clone()]);
        let names = Names::new(&dictionary, &mut Vec::new()).unwrap();
        method(&emit_accessor(field, true, &names, Lifetime::Receiver)).to_owned()
    }

    /// An accessor from its signature on, without its doc comment.
    fn method(accessor: &str) -> &str {
        &accessor[accessor.find("    pub fn").unwrap()..]
    }

    fn scope_signature(field: &Field) -> String {
        let accessor = accessor(field, Lifetime::Scope);
        method(&accessor).lines().next().unwrap().trim().to_owned()
    }

    #[test]
    fn an_accessor_is_documented_and_found_by_its_fix_name() {
        let accessor = accessor(&field("ClOrdID", 11, DataType::String), Lifetime::Receiver);

        assert!(accessor.starts_with(
            "    /// The `ClOrdID` (11) field.\n    #[doc(alias = \"ClOrdID\")]\n    pub fn cl_ord_id("
        ));
    }

    #[test]
    fn an_accessor_named_like_its_field_has_no_alias() {
        let accessor = accessor(&field("symbol", 55, DataType::String), Lifetime::Receiver);

        assert!(accessor.starts_with("    /// The `symbol` (55) field.\n    pub fn symbol("));
    }

    #[test]
    fn a_scope_string_borrows_for_the_scope() {
        assert_eq!(
            scope_signature(&field("PartyID", 448, DataType::String)),
            "pub fn party_id(&self) -> Result<Option<&'a str>, Invalid<448>> {"
        );
    }

    #[test]
    fn a_char_reads_as_text() {
        assert_eq!(
            scope_signature(&field("OptAttribute", 206, DataType::Char)),
            "pub fn opt_attribute(&self) -> Result<Option<&'a str>, Invalid<206>> {"
        );
    }

    #[test]
    fn an_int_based_type_reads_as_an_integer() {
        assert_eq!(
            scope_signature(&field("HeartBtInt", 108, DataType::Int)),
            "pub fn heart_bt_int(&self) -> Result<Option<i64>, Invalid<108>> {"
        );
    }

    #[test]
    fn a_sequence_number_reads_as_an_unsigned_integer() {
        assert_eq!(
            method(&accessor(
                &field("MsgSeqNum", 34, DataType::SeqNum),
                Lifetime::Receiver
            )),
            "    pub fn msg_seq_num(&self) -> Result<Option<u64>, Invalid<34>> {\n        match self.0.get_uint(Tag(34)) {\n            Ok(value) => Ok(value),\n            Err(_) => Err(Invalid),\n        }\n    }\n"
        );
    }

    #[test]
    fn a_required_field_reads_as_its_value_or_is_missing() {
        assert_eq!(
            required(&field("ClOrdID", 11, DataType::String)),
            "    pub fn cl_ord_id(&self) -> Result<&str, ReadError> {\n        match self.0.get_str(Tag(11))? {\n            Some(value) => Ok(value),\n            None => Err(ReadError::Missing { tag: Tag(11) }),\n        }\n    }\n"
        );
    }

    #[test]
    fn a_required_field_read_as_bytes_is_its_bytes_or_missing() {
        assert_eq!(
            required(&field("Price", 44, DataType::Other("PRICE".to_owned()))),
            "    pub fn price_raw(&self) -> Result<&[u8], ReadError> {\n        match self.0.get(Tag(44)) {\n            Some(value) => Ok(value),\n            None => Err(ReadError::Missing { tag: Tag(44) }),\n        }\n    }\n"
        );
    }

    #[test]
    fn a_boolean_reads_as_a_bool() {
        assert_eq!(
            scope_signature(&field("LocateReqd", 114, DataType::Boolean)),
            "pub fn locate_reqd(&self) -> Result<Option<bool>, Invalid<114>> {"
        );
    }

    #[test]
    fn a_float_reads_as_a_decimal() {
        assert_eq!(
            scope_signature(&field("Price", 44, DataType::Price)),
            "pub fn price(&self) -> Result<Option<Decimal>, Invalid<44>> {"
        );
    }

    #[test]
    fn a_date_reads_as_a_date() {
        assert_eq!(
            scope_signature(&field("SettlDate", 64, DataType::LocalMktDate)),
            "pub fn settl_date(&self) -> Result<Option<Date>, Invalid<64>> {"
        );
    }

    #[test]
    fn a_month_year_reads_as_a_month_year() {
        assert_eq!(
            scope_signature(&field("MaturityMonthYear", 200, DataType::MonthYear)),
            "pub fn maturity_month_year(&self) -> Result<Option<MonthYear>, Invalid<200>> {"
        );
    }

    #[test]
    fn a_utc_time_reads_as_a_time() {
        assert_eq!(
            scope_signature(&field("MDEntryTime", 273, DataType::UtcTimeOnly)),
            "pub fn md_entry_time(&self) -> Result<Option<Time>, Invalid<273>> {"
        );
    }

    #[test]
    fn a_utc_timestamp_reads_as_a_utc_timestamp() {
        assert_eq!(
            scope_signature(&field("TransactTime", 60, DataType::UtcTimestamp)),
            "pub fn transact_time(&self) -> Result<Option<UtcTimestamp>, Invalid<60>> {"
        );
    }

    #[test]
    fn a_data_field_reads_as_bytes_borrowed_for_the_scope() {
        let signature = Field {
            length_tag: Some(Tag(93)),
            ..field("Signature", 89, DataType::Data)
        };
        let length = field("SignatureLength", 93, DataType::Length);
        let dictionary = message_with(vec![length, signature.clone()]);
        let names = Names::new(&dictionary, &mut Vec::new()).unwrap();
        let accessor = emit_accessor(&signature, false, &names, Lifetime::Scope);

        assert_eq!(
            method(&accessor).lines().next().unwrap().trim(),
            "pub fn signature(&self) -> Result<Option<&'a [u8]>, Invalid<89>> {"
        );
    }

    #[test]
    fn a_scope_raw_value_borrows_for_the_scope() {
        let price = field("Price", 44, DataType::Other("PRICE".to_owned()));
        assert_eq!(
            scope_signature(&price),
            "pub fn price_raw(&self) -> Result<Option<&'a [u8]>, Invalid<44>> {"
        );
    }

    #[test]
    fn an_optional_field_read_as_bytes_never_fails() {
        let price = field("Price", 44, DataType::Other("PRICE".to_owned()));

        assert_eq!(
            method(&accessor(&price, Lifetime::Receiver)),
            "    pub fn price_raw(&self) -> Result<Option<&[u8]>, Invalid<44>> {\n        Ok(self.0.get(Tag(44)))\n    }\n"
        );
    }

    fn with_value(mut field: Field) -> Field {
        field.values = vec![EnumValue {
            value: "1".to_owned(),
            description: "FIRST".to_owned(),
        }];
        field
    }

    #[test]
    fn a_required_enum_classifies_its_value_or_is_missing() {
        assert_eq!(
            required(&with_value(field("OrdType", 40, DataType::Char))),
            "    pub fn ord_type(&self) -> Result<OrdType<'_>, ReadError> {\n        match self.0.get_str(Tag(40))? {\n            Some(value) => Ok(OrdType::from_value(value)),\n            None => Err(ReadError::Missing { tag: Tag(40) }),\n        }\n    }\n"
        );
    }

    #[test]
    fn a_scope_enum_borrows_for_the_scope() {
        let ord_type = with_value(field("OrdType", 40, DataType::Char));
        assert_eq!(
            scope_signature(&ord_type),
            "pub fn ord_type(&self) -> Result<Option<OrdType<'a>>, Invalid<40>> {"
        );
    }

    #[test]
    fn an_int_coded_enum_borrows_nothing() {
        let party_role = with_value(field("PartyRole", 452, DataType::Int));
        assert_eq!(
            scope_signature(&party_role),
            "pub fn party_role(&self) -> Result<Option<PartyRole>, Invalid<452>> {"
        );
    }

    #[test]
    fn a_multiple_value_enum_reads_all_its_values() {
        let exec_inst = with_value(field("ExecInst", 18, DataType::MultipleStringValue));
        let accessor = accessor(&exec_inst, Lifetime::Receiver);

        assert_eq!(
            method(&accessor),
            "    pub fn exec_inst(&self) -> Result<Option<MultipleValues<'_, ExecInst<'_>>>, Invalid<18>> {\n        match self.0.get_multiple_values(Tag(18)) {\n            Ok(value) => Ok(value),\n            Err(_) => Err(Invalid),\n        }\n    }\n"
        );
    }

    #[test]
    fn a_scope_multiple_value_enum_borrows_for_the_scope() {
        let exec_inst = with_value(field("ExecInst", 18, DataType::MultipleCharValue));
        assert_eq!(
            scope_signature(&exec_inst),
            "pub fn exec_inst(&self) -> Result<Option<MultipleValues<'a, ExecInst<'a>>>, Invalid<18>> {"
        );
    }

    #[test]
    fn a_multiple_value_field_without_values_reads_text_values() {
        let exec_inst = field("ExecInst", 18, DataType::MultipleStringValue);
        assert_eq!(
            scope_signature(&exec_inst),
            "pub fn exec_inst(&self) -> Result<Option<MultipleValues<'a, &'a str>>, Invalid<18>> {"
        );
    }

    #[test]
    fn an_enum_reads_through_its_base_type() {
        let party_role = with_value(field("PartyRole", 452, DataType::NumInGroup));
        let ord_type = with_value(field("OrdType", 40, DataType::Char));
        let body = |field: &Field| {
            let accessor = accessor(field, Lifetime::Receiver);
            let lines: Vec<&str> = method(&accessor).lines().map(str::trim).collect();
            lines[1..3].join(" ")
        };

        assert_eq!(
            body(&party_role),
            "match self.0.get_int(Tag(452)) { Ok(value) => Ok(value.map(PartyRole::from_value)),"
        );
        assert_eq!(
            body(&ord_type),
            "match self.0.get_str(Tag(40)) { Ok(value) => Ok(value.map(OrdType::from_value)),"
        );
    }

    #[test]
    fn string_literals_escape_what_is_not_printable_ascii() {
        assert_eq!(str_literal("a\"b\\c"), r#""a\"b\\c""#);
        assert_eq!(str_literal("\u{1}\u{e9}"), r#""\u{1}\u{e9}""#);
    }
}
