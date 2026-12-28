//! The checked-in generated module tree stays fresh and drives typed
//! access end to end: dictionary XML to generated code to reads over a frame.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bytes::Bytes;
use refix_codegen::rust::generate;
use refix_dictionary::quickfix;
use refix_message::{
    Date, Decimal, Invalid, MonthYear, Outbound, RawMessage, ReadError, Required, Tag, Time,
    TimePrecision, Tokenizer, UtcTimestamp, WriteError,
};
use std::borrow::Cow;

// Not every generated item is read here, e.g. `DIALECT`.
#[allow(dead_code)]
#[path = "data/toy_generated/mod.rs"]
mod toy;

use toy::builders::{
    CommissionDataBuilder, MassQuoteBuilder, NeedsClOrdID, NeedsCommission, NeedsInstrument,
    NeedsOrdType, NeedsOrderQtyData, NeedsOrigClOrdID, NeedsQuoteSets, NeedsUnderlyingSymbol,
    OrderCancelRequestBuilder, UnderlyingInstrumentBuilder,
};
use toy::{
    ExecInst, Header, Instrument, Logon, MassQuote, Message, NewOrderSingle, OrdType,
    OrderCancelRequest, PartyRole,
};

const TOY_XML: &str = include_str!("data/toy.xml");

/// The checked-in tree's files by path.
fn checked_in() -> BTreeMap<PathBuf, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/toy_generated");
    let mut files = BTreeMap::new();
    for folder in ["", "builders", "components", "messages"] {
        for entry in std::fs::read_dir(root.join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|extension| extension == "rs") {
                let name = path.file_name().unwrap();
                let code = std::fs::read_to_string(&path).unwrap();
                files.insert(Path::new(folder).join(name), code);
            }
        }
    }
    files
}

#[test]
fn the_checked_in_module_tree_is_fresh() {
    let parsed = quickfix::parse(TOY_XML).unwrap();
    let package = generate(&parsed.dictionary, "toy.xml").unwrap();

    let generated: BTreeMap<PathBuf, String> = package
        .modules
        .into_iter()
        .map(|module| (module.path, module.code))
        .collect();
    assert_eq!(generated, checked_in());
}

#[test]
fn the_toy_generates_without_warnings() {
    let parsed = quickfix::parse(TOY_XML).unwrap();
    let generated = generate(&parsed.dictionary, "toy.xml").unwrap();

    assert!(parsed.warnings.is_empty());
    assert!(generated.warnings.is_empty());
}

/// A complete frame around the `|`-delimited `body`, with correct
/// BodyLength and CheckSum.
fn frame(body: &str) -> Bytes {
    let body = body.replace('|', "\x01");
    let mut bytes = format!("8=FIX.4.4\x019={}\x01", body.len()).into_bytes();
    bytes.extend_from_slice(body.as_bytes());
    let sum = bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    bytes.extend_from_slice(format!("10={sum:03}\x01").as_bytes());
    Bytes::from(bytes)
}

fn read_order(raw: RawMessage) -> NewOrderSingle {
    let Message::NewOrderSingle(order) = Message::from_raw(raw) else {
        panic!("expected a NewOrderSingle");
    };
    order
}

fn read_quote(raw: RawMessage) -> MassQuote {
    let Message::MassQuote(quote) = Message::from_raw(raw) else {
        panic!("expected a MassQuote");
    };
    quote
}

fn read_logon(raw: RawMessage) -> Logon {
    let Message::Logon(logon) = Message::from_raw(raw) else {
        panic!("expected a Logon");
    };
    logon
}

#[test]
fn typed_reads_over_a_tokenized_frame() {
    let raw = Tokenizer::default()
        .tokenize(frame(
            "35=D|11=ORDER-1|38=200|44=101.5|64=20261103|200=202612|114=Y|273=14:29:51.123456789|40=1|",
        ))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(NewOrderSingle::MSG_TYPE, "D");
    assert_eq!(order.raw().get(Tag(35)), Some(b"D".as_slice()));
    assert_eq!(order.cl_ord_id(), Ok("ORDER-1"));
    assert_eq!(order.order_qty_data().order_qty(), Ok(Some(200)));
    assert_eq!(order.price(), Ok(Some(Decimal::new(1015, -1))));
    assert_eq!(
        order.settl_date(),
        Ok(Some(Date::new(2026, 11, 3).unwrap()))
    );
    assert_eq!(
        order.maturity_month_year(),
        Ok(Some(MonthYear::new(2026, 12).unwrap()))
    );
    assert_eq!(order.locate_reqd(), Ok(Some(true)));
    assert_eq!(
        order.md_entry_time(),
        Ok(Some(
            Time::new(52_191_123_456_789, TimePrecision::NANOS).unwrap()
        ))
    );
    assert_eq!(order.ord_type(), Ok(Some(OrdType::Market)));
}

#[test]
fn reads_each_message_as_its_msg_type_names() {
    let order = Tokenizer::default()
        .tokenize(frame("35=D|11=ORDER-1|"))
        .unwrap();
    let logon = Tokenizer::default().tokenize(frame("35=A|")).unwrap();

    let Message::NewOrderSingle(order) = Message::from_raw(order) else {
        panic!("expected a NewOrderSingle");
    };
    assert_eq!(order.cl_ord_id(), Ok("ORDER-1"));
    assert!(matches!(Message::from_raw(logon), Message::Logon(_)));
}

#[test]
fn an_unknown_msg_type_reads_as_unrecognized() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=ZZ|58=hello|"))
        .unwrap();

    let Message::Unrecognized(raw) = Message::from_raw(raw) else {
        panic!("expected an unrecognized message");
    };
    assert_eq!(raw.get(Tag(58)), Some(b"hello".as_slice()));
}

#[test]
fn a_message_prints_its_name_and_wire_form() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|11=ORDER-1|"))
        .unwrap();
    let wire = raw.to_string();
    let order = read_order(raw);

    assert_eq!(order.to_string(), wire);
    assert_eq!(format!("{order:?}"), format!("NewOrderSingle({wire})"));
}

#[test]
fn the_message_enum_prints_as_the_message_it_holds() {
    let order = Tokenizer::default()
        .tokenize(frame("35=D|11=ORDER-1|"))
        .unwrap();
    let unknown = Tokenizer::default()
        .tokenize(frame("35=ZZ|58=hello|"))
        .unwrap();
    let order_wire = order.to_string();
    let unknown_wire = unknown.to_string();

    let order = Message::from_raw(order);
    let unknown = Message::from_raw(unknown);

    assert_eq!(order.to_string(), order_wire);
    assert_eq!(
        format!("{order:?}"),
        format!("NewOrderSingle({order_wire})")
    );
    assert_eq!(unknown.to_string(), unknown_wire);
    assert_eq!(
        format!("{unknown:?}"),
        format!("Unrecognized({unknown_wire})")
    );
}

/// What a session takes from a message it sends.
fn outbound<'a>(message: impl Outbound<'a>) -> (&'a str, Cow<'a, RawMessage>) {
    (message.msg_type(), message.fields())
}

#[test]
fn a_message_lends_its_fields_by_reference_and_gives_them_by_value() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|11=ORDER-1|"))
        .unwrap();
    let wire = raw.to_string();
    let order = read_order(raw);

    let (msg_type, fields) = outbound(&order);
    assert_eq!(msg_type, "D");
    assert!(matches!(fields, Cow::Borrowed(_)));
    assert_eq!(fields.to_string(), wire);

    let (msg_type, fields) = outbound(order);
    assert_eq!(msg_type, "D");
    assert!(matches!(fields, Cow::Owned(_)));
    assert_eq!(fields.to_string(), wire);
}

#[test]
fn the_message_enum_lends_the_fields_of_the_message_it_holds() {
    let order = Tokenizer::default()
        .tokenize(frame("35=D|11=ORDER-1|"))
        .unwrap();
    let unknown = Tokenizer::default()
        .tokenize(frame("35=ZZ|58=hello|"))
        .unwrap();
    let order_wire = order.to_string();
    let unknown_wire = unknown.to_string();

    let order = Message::from_raw(order);
    let unknown = Message::from_raw(unknown);

    let (msg_type, fields) = outbound(&order);
    assert_eq!(msg_type, "D");
    assert_eq!(fields.to_string(), order_wire);
    let (msg_type, fields) = outbound(&unknown);
    assert_eq!(msg_type, "ZZ");
    assert_eq!(fields.to_string(), unknown_wire);
}

#[test]
fn an_absent_field_reads_as_none() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|11=ORDER-1|"))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(order.order_qty_data().order_qty(), Ok(None));
    assert_eq!(order.price(), Ok(None));
    assert_eq!(order.settl_date(), Ok(None));
    assert_eq!(order.maturity_month_year(), Ok(None));
    assert_eq!(order.locate_reqd(), Ok(None));
    assert_eq!(order.md_entry_time(), Ok(None));
    assert_eq!(order.ord_type(), Ok(None));
}

#[test]
fn an_optional_field_can_be_required() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|44=101.25|"))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(order.price().required(), Ok(Decimal::new(10125, -2)));
    assert_eq!(
        order.settl_date().required(),
        Err(ReadError::Missing { tag: Tag(64) })
    );
}

#[test]
fn an_absent_required_field_reads_as_missing() {
    let raw = Tokenizer::default().tokenize(frame("35=D|40=1|")).unwrap();

    let order = read_order(raw);

    assert_eq!(order.cl_ord_id(), Err(ReadError::Missing { tag: Tag(11) }));
}

#[test]
fn a_negative_sequence_number_reads_as_an_error() {
    let raw = Tokenizer::default().tokenize(frame("35=D|34=-7|")).unwrap();

    let order = read_order(raw);

    assert_eq!(
        order.header().msg_seq_num(),
        Err(ReadError::Invalid { tag: Tag(34) })
    );
}

#[test]
fn an_unrecognized_enum_value_is_representable() {
    let raw = Tokenizer::default().tokenize(frame("35=D|40=X|")).unwrap();

    let order = read_order(raw);

    assert_eq!(order.ord_type(), Ok(Some(OrdType::Unrecognized("X"))));
}

#[test]
fn a_malformed_value_reads_as_an_error() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|38=12x3|"))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(order.order_qty_data().order_qty(), Err(Invalid));
}

#[test]
fn typed_reads_over_groups() {
    let raw = Tokenizer::default()
        .tokenize(frame(
            "35=D|11=ORDER-1|453=2|448=AL|802=1|523=DESK-1|448=BOB|38=200|",
        ))
        .unwrap();

    let order = read_order(raw);
    let parties = order.party_ids().unwrap();

    let ids: Vec<&str> = parties
        .iter()
        .map(|party| party.party_id().unwrap())
        .collect();
    assert_eq!(ids, ["AL", "BOB"]);

    let sub_ids = parties.get(0).unwrap().party_sub_ids().unwrap();
    assert_eq!(sub_ids.len(), 1);
    assert_eq!(sub_ids.get(0).unwrap().party_sub_id(), Ok("DESK-1"));
    assert!(parties.get(1).unwrap().party_sub_ids().unwrap().is_empty());

    assert_eq!(order.order_qty_data().order_qty(), Ok(Some(200)));
}

#[test]
fn an_absent_group_reads_as_empty() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|11=ORDER-1|"))
        .unwrap();

    let order = read_order(raw);

    assert!(order.party_ids().unwrap().is_empty());
}

#[test]
fn an_optional_group_can_be_required() {
    let absent = Tokenizer::default()
        .tokenize(frame("35=D|11=ORDER-1|"))
        .unwrap();
    let present = Tokenizer::default()
        .tokenize(frame("35=D|453=1|448=AL|"))
        .unwrap();

    let absent = read_order(absent);
    let present = read_order(present);

    assert_eq!(
        absent.party_ids().required().err(),
        Some(ReadError::Missing { tag: Tag(453) })
    );
    assert_eq!(present.party_ids().required().unwrap().len(), 1);
}

#[test]
fn an_absent_required_group_reads_as_missing() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=i|117=Q1|"))
        .unwrap();

    let quote = read_quote(raw);

    assert_eq!(
        quote.quote_sets().err(),
        Some(ReadError::Missing { tag: Tag(296) })
    );
}

#[test]
fn a_required_group_with_a_count_of_zero_reads_as_empty() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=i|117=Q1|296=0|"))
        .unwrap();

    let quote = read_quote(raw);

    assert!(quote.quote_sets().unwrap().is_empty());
}

#[test]
fn a_malformed_group_reads_as_an_error() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|453=2|448=AL|38=200|"))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(order.party_ids().unwrap_err(), Invalid);
}

#[test]
fn a_header_field_after_a_group_ends_it() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=A|384=1|372=D|49=SENDER|"))
        .unwrap();

    let logon = read_logon(raw);

    let msg_types = logon.msg_types().unwrap();
    assert_eq!(msg_types.get(0).unwrap().raw().get(Tag(49)), None);
}

#[test]
fn reads_the_header_and_trailer() {
    let raw = Tokenizer::default()
        .tokenize(frame(
            "35=D|49=SENDER|56=TARGET|34=7|52=20261030-14:29:51.123456789|11=ORDER-1|93=4|89=SIGN|",
        ))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(order.header().begin_string(), Ok("FIX.4.4"));
    assert_eq!(order.header().msg_seq_num(), Ok(7));
    assert_eq!(order.header().msg_type(), Ok("D"));
    assert_eq!(order.header().sender_comp_id(), Ok("SENDER"));
    assert_eq!(order.header().target_comp_id(), Ok("TARGET"));
    assert_eq!(
        order.header().sending_time(),
        Ok(UtcTimestamp::new(
            1_793_370_591_123_456_789,
            TimePrecision::NANOS
        ))
    );
    assert_eq!(order.trailer().signature(), Ok(Some(b"SIGN".as_slice())));
    assert!(order.trailer().check_sum().is_ok());
}

#[test]
fn reads_a_header_without_the_message_type() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|49=SENDER|11=ORDER-1|"))
        .unwrap();

    let header = Header::from(raw.scope());

    assert_eq!(header.sender_comp_id(), Ok("SENDER"));
}

#[test]
fn a_message_header_ends_its_groups_where_the_body_starts() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=A|627=2|628=HOP-1|628=HOP-2|384=1|372=D|"))
        .unwrap();

    let logon = read_logon(raw);

    let hops = logon.header().hops().unwrap();
    let hop_ids: Vec<&str> = hops.iter().map(|hop| hop.hop_comp_id().unwrap()).collect();
    assert_eq!(hop_ids, ["HOP-1", "HOP-2"]);
    assert_eq!(hops.get(1).unwrap().raw().get(Tag(384)), None);
}

#[test]
fn a_header_without_the_message_type_keeps_body_fields_in_its_last_group() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=A|627=2|628=HOP-1|628=HOP-2|384=1|372=D|"))
        .unwrap();

    let header = Header::from(raw.scope());

    let last = header.hops().unwrap().get(1).unwrap();
    assert_eq!(last.hop_comp_id(), Ok("HOP-2"));
    assert_eq!(last.raw().get(Tag(384)), Some(b"1".as_slice()));
}

#[test]
fn reads_a_group_declared_in_its_message() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=A|384=2|372=D|372=8|"))
        .unwrap();

    let logon = read_logon(raw);

    let msg_types: Vec<&str> = logon
        .msg_types()
        .unwrap()
        .iter()
        .map(|msg_type| msg_type.ref_msg_type().unwrap())
        .collect();
    assert_eq!(msg_types, ["D", "8"]);
}

#[test]
fn reads_a_group_declared_in_a_group_instance() {
    let raw = Tokenizer::default()
        .tokenize(frame(
            "35=i|117=Q1|296=2|302=SET-1|295=2|299=E1|299=E2|302=SET-2|295=1|299=E3|",
        ))
        .unwrap();

    let quote = read_quote(raw);

    let mut entries = Vec::new();
    for set in &quote.quote_sets().unwrap() {
        for entry in &set.quote_entries().unwrap() {
            entries.push((set.quote_set_id().unwrap(), entry.quote_entry_id().unwrap()));
        }
    }
    assert_eq!(
        entries,
        [("SET-1", "E1"), ("SET-1", "E2"), ("SET-2", "E3"),]
    );
}

#[test]
fn an_absent_group_in_a_group_instance_reads_as_empty() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=i|117=Q1|296=1|302=SET-1|"))
        .unwrap();

    let quote = read_quote(raw);
    let sets = quote.quote_sets().unwrap();

    assert!(sets.get(0).unwrap().quote_entries().unwrap().is_empty());
}

#[test]
fn a_group_type_is_named_after_what_declares_it() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=i|117=Q1|296=1|302=SET-1|295=1|299=E1|"))
        .unwrap();

    let quote = read_quote(raw);
    let sets = quote.quote_sets().unwrap();
    let set: toy::MassQuoteQuoteSets<'_> = sets.get(0).unwrap();
    let entries = set.quote_entries().unwrap();
    let entry: toy::MassQuoteQuoteSetsQuoteEntries<'_> = entries.get(0).unwrap();

    assert_eq!(entry.quote_entry_id(), Ok("E1"));
}

#[test]
fn reads_a_component_through_its_view() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|11=ORDER-1|55=ACME|1186=schema.xsd|38=200|"))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(order.instrument().symbol(), Ok(Some("ACME")));
    assert_eq!(order.order_qty_data().order_qty(), Ok(Some(200)));
    assert_eq!(
        order.instrument().security_xml().security_xml_schema(),
        Ok(Some("schema.xsd"))
    );
}

#[test]
fn a_value_outlives_the_view_it_was_read_through() {
    fn symbol_of<'a>(instrument: Instrument<'a>) -> Option<&'a str> {
        instrument.symbol().unwrap()
    }
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|11=ORDER-1|55=ACME|"))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(symbol_of(order.instrument()), Some("ACME"));
}

#[test]
fn a_view_reads_the_groups_of_its_component() {
    let raw = Tokenizer::default()
        .tokenize(frame(
            "35=D|11=ORDER-1|55=ACME|454=2|455=ALT-1|455=ALT-2|38=200|",
        ))
        .unwrap();

    let order = read_order(raw);
    let alt_ids: Vec<&str> = order
        .instrument()
        .security_alt_id()
        .unwrap()
        .iter()
        .map(|alt_id| alt_id.security_alt_id().unwrap())
        .collect();

    assert_eq!(alt_ids, ["ALT-1", "ALT-2"]);
    assert_eq!(order.order_qty_data().order_qty(), Ok(Some(200)));
}

#[test]
fn a_group_instance_reaches_a_component_through_its_view() {
    let raw = Tokenizer::default()
        .tokenize(frame(
            "35=i|117=Q1|296=1|302=SET-1|295=2|299=E1|55=ACME|454=1|455=ALT-1|299=E2|55=INIT|",
        ))
        .unwrap();

    let quote = read_quote(raw);
    let sets = quote.quote_sets().unwrap();
    let entries = sets.get(0).unwrap().quote_entries().unwrap();
    let symbols: Vec<Option<&str>> = entries
        .iter()
        .map(|entry| entry.instrument().symbol().unwrap())
        .collect();
    let first = entries.get(0).unwrap().instrument();
    let second = entries.get(1).unwrap().instrument();

    assert_eq!(symbols, [Some("ACME"), Some("INIT")]);
    assert_eq!(first.security_alt_id().unwrap().len(), 1);
    assert!(second.security_alt_id().unwrap().is_empty());
}

#[test]
fn a_group_instance_and_its_view_read_a_field_they_both_list() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=i|117=Q1|296=1|302=SET-1|295=1|299=E1|55=ACME|"))
        .unwrap();

    let quote = read_quote(raw);
    let sets = quote.quote_sets().unwrap();
    let entries = sets.get(0).unwrap().quote_entries().unwrap();
    let entry = entries.get(0).unwrap();

    assert_eq!(entry.symbol().unwrap(), Some("ACME"));
    assert_eq!(entry.instrument().symbol().unwrap(), Some("ACME"));
}

#[test]
fn a_view_prints_the_fields_of_its_component() {
    let raw = Tokenizer::default()
        .tokenize(frame(
            "35=D|11=ORDER-1|55=ACME|454=1|455=ALT-1|1186=schema.xsd|38=200|",
        ))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(
        format!("{:?}", order.instrument()),
        "Instrument(55=ACME|454=1|455=ALT-1|1186=schema.xsd)"
    );
    assert_eq!(
        format!("{:?}", order.instrument().security_xml()),
        "SecurityXML(1186=schema.xsd)"
    );
    assert_eq!(
        format!("{:?}", order.order_qty_data()),
        "OrderQtyData(38=200)"
    );
}

#[test]
fn a_view_in_a_group_instance_prints_that_instance_alone() {
    let raw = Tokenizer::default()
        .tokenize(frame(
            "35=i|117=Q1|296=1|302=SET-1|295=2|299=E1|55=ACME|299=E2|55=INIT|",
        ))
        .unwrap();

    let quote = read_quote(raw);
    let sets = quote.quote_sets().unwrap();
    let entries = sets.get(0).unwrap().quote_entries().unwrap();

    assert_eq!(
        format!("{:?}", entries.get(1).unwrap().instrument()),
        "Instrument(55=INIT)"
    );
}

#[test]
fn warm_up_builds_every_known_tags_list() {
    let files = checked_in();
    let lists: usize = files
        .values()
        .map(|code| code.matches("LazyKnownTags::new(").count())
        .sum();
    let root = &files[Path::new("mod.rs")];
    let (_, warm_up) = root.split_once("pub fn warm_up() {\n").unwrap();
    let built = warm_up.lines().take_while(|line| *line != "}").count();

    assert_eq!(built, lists);
}

#[test]
fn a_group_reads_the_same_after_a_warm_up() {
    toy::warm_up();
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|453=2|448=AL|448=BOB|"))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(order.party_ids().unwrap().len(), 2);
}

#[test]
fn a_group_instance_prints_its_own_fields() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|453=2|448=AL|802=1|523=S1|448=BOB|"))
        .unwrap();

    let order = read_order(raw);
    let parties = order.party_ids().unwrap();
    let first = parties.get(0).unwrap();
    let sub_ids = first.party_sub_ids().unwrap();

    assert_eq!(format!("{first:?}"), "Parties(448=AL|802=1|523=S1)");
    assert_eq!(
        format!("{:?}", sub_ids.get(0).unwrap()),
        "PtysSubGrp(523=S1)"
    );
    assert_eq!(format!("{:?}", parties.get(1).unwrap()), "Parties(448=BOB)");
}

#[test]
fn a_header_and_a_trailer_print_their_own_fields() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|49=SENDER|627=1|628=HOP-1|11=ORDER-1|"))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(
        format!("{:?}", order.header()),
        "Header(8=FIX.4.4|9=42|35=D|49=SENDER|627=1|628=HOP-1)"
    );
    assert_eq!(format!("{:?}", order.trailer()), "Trailer(10=255)");
}

#[test]
fn an_int_coded_enum_reads_by_value() {
    let raw = Tokenizer::default()
        .tokenize(frame(
            "35=D|453=3|448=AL|452=3|448=BO|452=03|448=CY|452=99|",
        ))
        .unwrap();

    let order = read_order(raw);

    let roles: Vec<Option<PartyRole>> = order
        .party_ids()
        .unwrap()
        .iter()
        .map(|party| party.party_role().unwrap())
        .collect();
    assert_eq!(
        roles,
        [
            Some(PartyRole::ClientId),
            Some(PartyRole::ClientId),
            Some(PartyRole::Unrecognized(99)),
        ]
    );
    assert_eq!(PartyRole::ClientId.value(), 3);
}

#[test]
fn a_non_integer_int_coded_enum_is_an_error() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|453=1|448=AL|452=X|"))
        .unwrap();

    let order = read_order(raw);
    let parties = order.party_ids().unwrap();

    assert_eq!(parties.get(0).unwrap().party_role(), Err(Invalid));
}

#[test]
fn a_multiple_value_field_reads_every_value() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|18=1 6 Z|"))
        .unwrap();

    let order = read_order(raw);
    let exec_inst = order.exec_inst().unwrap().unwrap();

    let values: Vec<ExecInst<'_>> = exec_inst.iter().collect();
    assert_eq!(
        values,
        [
            ExecInst::NotHeld,
            ExecInst::ParticipateDontInitiate,
            ExecInst::Unrecognized("Z"),
        ]
    );
    assert!(exec_inst.contains(ExecInst::NotHeld));
}

#[test]
fn a_multiple_value_field_without_listed_values_reads_text() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|1035=ADD AON|"))
        .unwrap();

    let order = read_order(raw);
    let values: Vec<&str> = order
        .desk_order_handling_inst()
        .unwrap()
        .unwrap()
        .iter()
        .collect();

    assert_eq!(values, ["ADD", "AON"]);
}

#[test]
fn badly_spaced_multiple_values_are_an_error() {
    let raw = Tokenizer::default()
        .tokenize(frame("35=D|18=1  6|"))
        .unwrap();

    let order = read_order(raw);

    assert_eq!(order.exec_inst().unwrap_err(), Invalid);
}

#[test]
fn a_built_message_holds_its_required_fields_in_the_dictionary_order() {
    let request = OrderCancelRequest::builder()
        .orig_cl_ord_id("ORDER-1")
        .cl_ord_id("ORDER-2")
        .instrument(|instrument| instrument.symbol("ACME"))
        .ord_type(OrdType::Limit)
        .build()
        .unwrap();

    assert_eq!(request.to_string(), "41=ORDER-1|11=ORDER-2|55=ACME|40=2");
    assert_eq!(request.orig_cl_ord_id(), Ok("ORDER-1"));
    assert_eq!(request.instrument().symbol(), Ok(Some("ACME")));
    assert_eq!(request.ord_type(), Ok(OrdType::Limit));
}

#[test]
fn a_builder_is_at_the_stage_of_the_member_it_takes_next() {
    let started: OrderCancelRequestBuilder<NeedsOrigClOrdID> = OrderCancelRequest::builder();
    let second: OrderCancelRequestBuilder<NeedsClOrdID> = started.orig_cl_ord_id("ORDER-1");
    let third: OrderCancelRequestBuilder<NeedsInstrument> = second.cl_ord_id("ORDER-2");
    let fourth: OrderCancelRequestBuilder<NeedsOrdType> = third.instrument(|instrument| instrument);
    let ready: OrderCancelRequestBuilder = fourth.ord_type(OrdType::Market);

    assert!(ready.build().is_ok());
}

#[test]
fn optional_fields_follow_the_required_ones_in_the_order_they_are_given() {
    let order = NewOrderSingle::builder()
        .cl_ord_id("ORDER-1")
        .ord_type(OrdType::Limit)
        .price(Decimal::new(10125, -2))
        .locate_reqd(true)
        .build()
        .unwrap();

    assert_eq!(order.to_string(), "11=ORDER-1|40=2|44=101.25|114=Y");
}

#[test]
fn an_optional_setter_writes_nothing_for_none() {
    let limit: Option<Decimal> = None;

    let order = NewOrderSingle::builder()
        .cl_ord_id("ORDER-1")
        .price(limit)
        .ord_type(Some(OrdType::Market))
        .settl_date(None)
        .build()
        .unwrap();

    assert_eq!(order.to_string(), "11=ORDER-1|40=1");
    assert_eq!(order.price(), Ok(None));
}

#[test]
fn a_multiple_value_field_is_written_with_a_space_between_its_values() {
    let handling = vec!["A", "B"];

    let order = NewOrderSingle::builder()
        .cl_ord_id("ORDER-1")
        .exec_inst(&[ExecInst::NotHeld, ExecInst::ParticipateDontInitiate])
        .desk_order_handling_inst(&handling)
        .build()
        .unwrap();

    assert_eq!(order.to_string(), "11=ORDER-1|18=1 6|1035=A B");
    let exec_inst = order.exec_inst().unwrap().unwrap();
    assert!(exec_inst.contains(ExecInst::ParticipateDontInitiate));
}

#[test]
fn a_value_that_holds_a_space_is_refused_among_multiple_values() {
    let refused = NewOrderSingle::builder()
        .cl_ord_id("ORDER-1")
        .exec_inst(&[ExecInst::Unrecognized("1 6")])
        .build()
        .err();

    assert_eq!(refused, Some(WriteError::SpaceInValue { tag: Tag(18) }));
}

/// An order cancel request at the stage after its required members.
fn cancel_request() -> OrderCancelRequestBuilder {
    OrderCancelRequest::builder()
        .orig_cl_ord_id("ORDER-1")
        .cl_ord_id("ORDER-2")
        .instrument(|instrument| instrument)
        .ord_type(OrdType::Limit)
}

#[test]
fn a_required_component_may_be_given_no_members() {
    let request = cancel_request().build().unwrap();

    assert_eq!(request.to_string(), "41=ORDER-1|11=ORDER-2|40=2");
}

#[test]
fn a_component_is_written_where_its_setter_is_called() {
    let request = cancel_request()
        .price(Decimal::new(10125, -2))
        .order_qty_data(|quantity| quantity.order_qty(100))
        .build()
        .unwrap();

    assert_eq!(
        request.to_string(),
        "41=ORDER-1|11=ORDER-2|40=2|44=101.25|38=100"
    );
    assert_eq!(request.order_qty_data().order_qty(), Ok(Some(100)));
}

#[test]
fn a_component_builds_the_components_it_holds() {
    let symbol = "ACME".to_owned();
    let schema = Some("urn:schema".to_owned());

    let request = OrderCancelRequest::builder()
        .orig_cl_ord_id("ORDER-1")
        .cl_ord_id("ORDER-2")
        .instrument(|instrument| {
            instrument
                .symbol(&symbol)
                .security_xml(|xml| xml.security_xml_schema(&schema))
        })
        .ord_type(OrdType::Limit)
        .build()
        .unwrap();

    assert_eq!(
        request.to_string(),
        "41=ORDER-1|11=ORDER-2|55=ACME|1186=urn:schema|40=2"
    );
}

#[test]
fn a_component_asks_for_its_required_members_once_it_is_given() {
    let request = cancel_request()
        .commission_data(|commission: CommissionDataBuilder<'_, NeedsCommission>| {
            let second: CommissionDataBuilder<'_, NeedsOrderQtyData> = commission.commission(5);
            let ready: CommissionDataBuilder<'_> =
                second.order_qty_data(|quantity| quantity.order_qty(100));
            ready.comm_type("3")
        })
        .build()
        .unwrap();

    assert_eq!(
        request.to_string(),
        "41=ORDER-1|11=ORDER-2|40=2|12=5|38=100|13=3"
    );
}

#[test]
fn a_group_is_built_from_single_instances_and_from_a_collection() {
    let clients = [("CLIENT-1", "DESK-1"), ("CLIENT-2", "DESK-2")];

    let order = NewOrderSingle::builder()
        .cl_ord_id("ORDER-1")
        .party_ids(|parties| {
            parties
                .instance(|party| {
                    party
                        .party_id("FIRM-A")
                        .party_role(PartyRole::ExecutingFirm)
                })
                .instances(clients, |party, (client, desk)| {
                    party.party_id(client).party_sub_ids(|sub_ids| {
                        sub_ids.instance(|sub_id| sub_id.party_sub_id(desk))
                    })
                })
        })
        .build()
        .unwrap();

    assert_eq!(
        order.to_string(),
        "11=ORDER-1|453=3|448=FIRM-A|452=1|448=CLIENT-1|802=1|523=DESK-1|448=CLIENT-2|802=1|523=DESK-2"
    );
    let parties = order.party_ids().unwrap();
    let last = parties.get(2).unwrap();
    assert_eq!(last.party_id(), Ok("CLIENT-2"));
    let sub_ids = last.party_sub_ids().unwrap();
    assert_eq!(sub_ids.get(0).unwrap().party_sub_id(), Ok("DESK-2"));
}

#[test]
fn an_instance_that_starts_with_a_component_takes_the_first_field_of_the_component_first() {
    let order = NewOrderSingle::builder()
        .cl_ord_id("ORDER-1")
        .underlyings(|underlyings| {
            underlyings.instance(|underlying| {
                underlying.underlying_instrument(
                    |instrument: UnderlyingInstrumentBuilder<'_, NeedsUnderlyingSymbol>| {
                        instrument
                            .underlying_symbol("ACME")
                            .underlying_security_id("US0000000001")
                    },
                )
            })
        })
        .build()
        .unwrap();

    assert_eq!(
        order.to_string(),
        "11=ORDER-1|711=1|311=ACME|309=US0000000001"
    );
}

#[test]
fn the_members_of_an_instance_are_written_in_the_order_of_the_dictionary() {
    let order = NewOrderSingle::builder()
        .cl_ord_id("ORDER-1")
        .party_ids(|parties| {
            parties.instance(|party| {
                party
                    .party_id("FIRM-A")
                    .party_sub_ids(|sub_ids| {
                        sub_ids.instance(|sub_id| sub_id.party_sub_id("DESK-1"))
                    })
                    .party_role(PartyRole::ExecutingFirm)
            })
        })
        .build()
        .unwrap();

    assert_eq!(
        order.to_string(),
        "11=ORDER-1|453=1|448=FIRM-A|452=1|802=1|523=DESK-1"
    );
}

#[test]
fn an_instance_that_is_given_its_first_field_twice_is_refused() {
    let built = NewOrderSingle::builder()
        .cl_ord_id("ORDER-1")
        .underlyings(|underlyings| {
            underlyings.instance(|underlying| {
                underlying.underlying_instrument(|instrument| {
                    instrument
                        .underlying_symbol("ACME")
                        .underlying_symbol("INIT")
                })
            })
        })
        .build();

    assert_eq!(
        built.err(),
        Some(WriteError::RepeatedField { tag: Tag(311) })
    );
}

#[test]
fn a_group_with_no_instances_is_left_out() {
    let none: [&str; 0] = [];

    let logon = Logon::builder()
        .msg_types(|msg_types| {
            msg_types.instances(none, |msg_type, name| msg_type.ref_msg_type(name))
        })
        .build()
        .unwrap();

    assert!(logon.raw().bytes().is_empty());
}

#[test]
fn a_required_group_is_a_stage_of_the_builder() {
    let started: MassQuoteBuilder<NeedsQuoteSets> = MassQuote::builder().quote_id("QUOTE-1");

    let quote = started
        .quote_sets(|sets| {
            sets.instance(|set| {
                set.quote_set_id("SET-1").quote_entries(|entries| {
                    entries.instance(|entry| {
                        entry
                            .quote_entry_id("ENTRY-1")
                            .instrument(|instrument| instrument.symbol("ACME"))
                    })
                })
            })
        })
        .build()
        .unwrap();

    assert_eq!(
        quote.to_string(),
        "117=QUOTE-1|296=1|302=SET-1|295=1|299=ENTRY-1|55=ACME"
    );
}

#[test]
fn a_required_group_with_no_instances_is_refused() {
    let built = MassQuote::builder()
        .quote_id("QUOTE-1")
        .quote_sets(|sets| sets)
        .build();

    assert_eq!(built.err(), Some(WriteError::EmptyGroup { tag: Tag(296) }));
}

#[test]
fn a_message_with_no_required_member_builds_at_once() {
    let logon = Logon::builder().build().unwrap();

    assert!(logon.raw().bytes().is_empty());
}

#[test]
fn a_built_message_holds_its_header_fields_before_its_other_fields() {
    let order = NewOrderSingle::builder()
        .header(|header| {
            header
                .on_behalf_of_comp_id("DESK")
                .hops(|hops| hops.instance(|hop| hop.hop_comp_id("HUB")))
        })
        .cl_ord_id("ORDER-1")
        .build()
        .unwrap();

    assert_eq!(order.to_string(), "115=DESK|627=1|628=HUB|11=ORDER-1");
    assert_eq!(order.header().on_behalf_of_comp_id(), Ok(Some("DESK")));
    assert_eq!(order.cl_ord_id(), Ok("ORDER-1"));
}

#[test]
fn build_returns_the_first_value_that_could_not_be_written() {
    let built = OrderCancelRequest::builder()
        .orig_cl_ord_id("")
        .cl_ord_id("ORDER\x012")
        .instrument(|instrument| instrument)
        .ord_type(OrdType::Limit)
        .build();

    let tag = Tag(41);
    assert_eq!(built.err(), Some(WriteError::EmptyValue { tag }));
}

/// The order in the frame around the `|`-delimited `body`.
fn received_order(body: &str) -> NewOrderSingle {
    let raw = Tokenizer::default().tokenize(frame(body)).unwrap();
    read_order(raw)
}

#[test]
fn a_component_is_copied_from_a_message_that_was_read() {
    let received = received_order(
        "35=D|49=ALPHA|56=BRAVO|34=2|52=20261112-09:30:00.000|11=ORDER-1|55=ACME|454=1|455=ALT|38=100|",
    );

    let request = OrderCancelRequest::builder()
        .orig_cl_ord_id("ORDER-1")
        .cl_ord_id("ORDER-2")
        .instrument(|instrument| instrument.copy_from(received.instrument()))
        .ord_type(OrdType::Limit)
        .order_qty_data(|quantity| quantity.copy_from(received.order_qty_data()))
        .build()
        .unwrap();

    assert_eq!(
        request.to_string(),
        "41=ORDER-1|11=ORDER-2|55=ACME|454=1|455=ALT|40=2|38=100"
    );
}

#[test]
fn a_member_set_twice_is_refused() {
    let built = NewOrderSingle::builder()
        .cl_ord_id("ORDER-1")
        .price(100)
        .price(200)
        .build();

    assert_eq!(
        built.err(),
        Some(WriteError::RepeatedField { tag: Tag(44) })
    );
}

#[test]
fn a_member_set_after_its_component_was_copied_is_refused() {
    let received = received_order("35=D|11=ORDER-1|55=ACME|454=2|455=ALT-1|455=ALT-2|");

    let built = NewOrderSingle::builder()
        .cl_ord_id("ORDER-2")
        .instrument(|instrument| instrument.copy_from(received.instrument()).symbol("INIT"))
        .build();

    assert_eq!(
        built.err(),
        Some(WriteError::RepeatedField { tag: Tag(55) })
    );
}

#[test]
fn the_instances_of_a_group_are_copied() {
    let first = NewOrderSingle::builder()
        .cl_ord_id("ORDER-1")
        .party_ids(|parties| {
            parties.instances(["FIRM-A", "FIRM-B"], |party, id| {
                party
                    .party_id(id)
                    .party_sub_ids(|sub_ids| sub_ids.instance(|sub_id| sub_id.party_sub_id("DESK")))
            })
        })
        .build()
        .unwrap();
    let parties = first.party_ids().unwrap();

    let second = NewOrderSingle::builder()
        .cl_ord_id("ORDER-2")
        .party_ids(|group| group.instances(&parties, |party, read| party.copy_from(read)))
        .build()
        .unwrap();

    assert_eq!(
        second.to_string(),
        "11=ORDER-2|453=2|448=FIRM-A|802=1|523=DESK|448=FIRM-B|802=1|523=DESK"
    );
}

#[test]
fn a_copied_header_leaves_out_what_framing_and_a_session_write() {
    let received = received_order(
        "35=D|49=ALPHA|56=BRAVO|115=CLIENT-7|34=2|52=20261112-09:30:00.000|11=ORDER-1|",
    );

    let order = NewOrderSingle::builder()
        .header(|header| header.copy_from(received.header()))
        .cl_ord_id("ORDER-2")
        .build()
        .unwrap();

    assert_eq!(order.to_string(), "115=CLIENT-7|11=ORDER-2");
}
