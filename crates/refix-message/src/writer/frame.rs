use super::{FieldWriter, SessionFields, WriteError, WrittenSize};
use crate::{Outbound, RawMessage, Tag};

/// The most bytes that `8=`, `9=` with its digits, `10=000` and their separators take.
const FRAMING_LEN: usize = 23;

/// Frames a message into a whole message.
///
/// Writes BeginString (8), BodyLength (9) and MsgType (35) with the type of `message`, then
/// `session_fields` and the fields of `message`, then CheckSum (10).
///
/// It is an error for `message` to hold a field that framing or a session writes.
/// `begin_string`, the type and the two CompIDs are checked as [`FieldWriter::write_str`] checks
/// a value.
///
/// # Panics
///
/// If the message passes 4 GiB.
pub fn frame<'a>(
    begin_string: &str,
    session_fields: &SessionFields<'_>,
    message: impl Outbound<'a>,
) -> Result<RawMessage, WriteError> {
    let mut written = FieldWriter::new();
    session_fields.write(&mut written)?;
    let msg_type = message.msg_type();
    frame_fields(begin_string, msg_type, &written.finish(), &message.fields())
}

/// Frames the fields of a message of `msg_type` into a whole message.
///
/// Writes BeginString (8), BodyLength (9) and MsgType (35), then `session_fields` and `fields`,
/// then CheckSum (10).
///
/// It is an error for `session_fields` or `fields` to hold one of those four fields.
///
/// It is also an error for `fields` to hold a field that a session writes: MsgSeqNum (34),
/// PossDupFlag (43), SenderCompID (49), SendingTime (52), TargetCompID (56), SecureDataLen (90),
/// SecureData (91), OrigSendingTime (122) or LastMsgSeqNumProcessed (369).
/// `begin_string` and `msg_type` are checked as [`FieldWriter::write_str`] checks a value.
///
/// ```
/// use refix_message::{FieldWriter, Tag, frame_raw};
///
/// let mut session_fields = FieldWriter::new();
/// session_fields.write_str(Tag(49), "BUYSIDE")?;
/// session_fields.write_str(Tag(56), "VENUE")?;
/// session_fields.write_int(Tag(34), 7);
/// let mut fields = FieldWriter::new();
/// fields.write_str(Tag(11), "ORDER-1")?;
///
/// let message = frame_raw("FIX.4.4", "D", &session_fields.finish(), fields.finish())?;
///
/// assert_eq!(
///     message.to_string(),
///     "8=FIX.4.4|9=41|35=D|49=BUYSIDE|56=VENUE|34=7|11=ORDER-1|10=041"
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Panics
///
/// If the message passes 4 GiB.
pub fn frame_raw(
    begin_string: &str,
    msg_type: &str,
    session_fields: &RawMessage,
    fields: RawMessage,
) -> Result<RawMessage, WriteError> {
    frame_fields(begin_string, msg_type, session_fields, &fields)
}

/// Frames `fields` after `session_fields`, as [`frame_raw`] describes.
fn frame_fields(
    begin_string: &str,
    msg_type: &str,
    session_fields: &RawMessage,
    fields: &RawMessage,
) -> Result<RawMessage, WriteError> {
    for part in [session_fields, fields] {
        if let Some(field) = part
            .raw_fields()
            .iter()
            .find(|field| field.tag.is_framing())
        {
            return Err(WriteError::ReservedTag { tag: field.tag });
        }
    }
    if let Some(field) = fields
        .raw_fields()
        .iter()
        .find(|field| field.tag.is_session())
    {
        return Err(WriteError::SessionTag { tag: field.tag });
    }
    let session_size = WrittenSize::of(session_fields.scope());
    let fields_size = WrittenSize::of(fields.scope());
    let counted = "35=".len() + msg_type.len() + 1 + session_size.len + fields_size.len;
    let len = begin_string.len() + counted + FRAMING_LEN;
    let field_count = 4 + session_fields.raw_fields().len() + fields.raw_fields().len();

    let mut writer = FieldWriter::with_capacity(len, field_count);
    writer.write_str(Tag::BEGIN_STRING, begin_string)?;
    writer.write_int(Tag::BODY_LENGTH, counted as i64);
    writer.write_str(Tag::MSG_TYPE, msg_type)?;
    writer.append(session_fields.scope(), &session_size);
    writer.append(fields.scope(), &fields_size);
    writer.check_sum();
    Ok(writer.finish())
}

impl FieldWriter {
    /// Writes CheckSum (10) for the bytes written so far.
    fn check_sum(&mut self) {
        let sum = self
            .bytes
            .iter()
            .fold(0u8, |sum, &byte| sum.wrapping_add(byte));
        let value_start = self.begin(Tag::CHECK_SUM);
        self.bytes
            .extend_from_slice(&[b'0' + sum / 100, b'0' + sum / 10 % 10, b'0' + sum % 10]);
        self.end(Tag::CHECK_SUM, value_start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::construct_valid_frame;
    use crate::{TimePrecision, Tokenizer, UtcTimestamp};
    use bytes::Bytes;
    use std::borrow::Cow;

    /// An order, as a generated message holds it.
    struct Order(RawMessage);

    impl Outbound<'static> for Order {
        fn msg_type(&self) -> &'static str {
            "D"
        }

        fn fields(self) -> Cow<'static, RawMessage> {
            Cow::Owned(self.0)
        }
    }

    impl<'a> Outbound<'a> for &'a Order {
        fn msg_type(&self) -> &'a str {
            "D"
        }

        fn fields(self) -> Cow<'a, RawMessage> {
            Cow::Borrowed(&self.0)
        }
    }

    /// 09:29:58.250123456 on 2 December 2026.
    const FIRST_SENT: i64 = 1_796_203_798_250_123_456;

    /// The fields of a session's seventh message, sent two seconds after [`FIRST_SENT`].
    fn session_fields() -> SessionFields<'static> {
        SessionFields {
            sender_comp_id: "BUYSIDE",
            target_comp_id: "VENUE",
            msg_seq_num: 7,
            sending_time: UtcTimestamp::new(FIRST_SENT + 2_000_000_000, TimePrecision::MILLIS),
            orig_sending_time: None,
            last_msg_seq_num_processed: None,
        }
    }

    fn header(seq: i64) -> RawMessage {
        let mut writer = FieldWriter::new();
        writer.write_str(Tag(49), "BUYSIDE").unwrap();
        writer.write_str(Tag(56), "VENUE").unwrap();
        writer.write_int(Tag(34), seq);
        writer.finish()
    }

    fn body() -> RawMessage {
        let mut writer = FieldWriter::new();
        writer.write_str(Tag(11), "ORDER-1").unwrap();
        writer.write_str(Tag(55), "ACME").unwrap();
        writer.finish()
    }

    fn empty() -> RawMessage {
        FieldWriter::new().finish()
    }

    #[test]
    fn frames_with_the_body_length_and_check_sum_of_the_bytes() {
        // Enough sequence numbers to pass through every width of both.
        for seq in 1..=1_000 {
            let message = frame_raw("FIX.4.4", "D", &header(seq), body()).unwrap();

            let fields = format!("35=D|49=BUYSIDE|56=VENUE|34={seq}|11=ORDER-1|55=ACME|");
            let expected = construct_valid_frame("FIX.4.4", &fields);
            assert_eq!(message.bytes().as_ref(), expected);
        }
    }

    #[test]
    fn frames_a_message_by_value_and_by_reference() {
        let order = Order(body());

        let lent = frame("FIX.4.4", &session_fields(), &order).unwrap();
        let given = frame("FIX.4.4", &session_fields(), order).unwrap();

        let expected = construct_valid_frame(
            "FIX.4.4",
            "35=D|49=BUYSIDE|56=VENUE|34=7|52=20261202-09:30:00.250|11=ORDER-1|55=ACME|",
        );
        assert_eq!(lent.bytes().as_ref(), expected);
        assert_eq!(given.bytes().as_ref(), expected);
    }

    #[test]
    fn marks_a_message_that_is_sent_again() {
        let session_fields = SessionFields {
            orig_sending_time: Some(UtcTimestamp::new(FIRST_SENT, TimePrecision::SECONDS)),
            last_msg_seq_num_processed: Some(41),
            ..session_fields()
        };

        let message = frame("FIX.4.4", &session_fields, Order(empty())).unwrap();

        let expected = construct_valid_frame(
            "FIX.4.4",
            "35=D|49=BUYSIDE|56=VENUE|34=7|43=Y|52=20261202-09:30:00.250|122=20261202-09:29:58|\
             369=41|",
        );
        assert_eq!(message.bytes().as_ref(), expected);
    }

    #[test]
    fn checks_the_comp_ids() {
        let no_sender = SessionFields {
            sender_comp_id: "",
            ..session_fields()
        };
        let split_target = SessionFields {
            target_comp_id: "VEN\x01UE",
            ..session_fields()
        };

        let empty = frame("FIX.4.4", &no_sender, Order(body()));
        let split = frame("FIX.4.4", &split_target, Order(body()));

        let tag = Tag::SENDER_COMP_ID;
        assert_eq!(empty.err(), Some(WriteError::EmptyValue { tag }));
        let tag = Tag::TARGET_COMP_ID;
        assert_eq!(split.err(), Some(WriteError::SeparatorInValue { tag }));
    }

    #[test]
    fn a_framed_message_reads_back_through_the_tokenizer() {
        let mut body = FieldWriter::new();
        body.write_str(Tag(58), "signed").unwrap();
        body.write_data(Tag(95), Tag(96), b"a\x01b=c").unwrap();
        let message = frame_raw("FIX.4.4", "B", &header(7), body.finish()).unwrap();

        let read = Tokenizer::default()
            .tokenize(message.bytes().clone())
            .unwrap();

        assert!(read.entries().eq(message.entries()));
        assert_eq!(read.get(Tag(96)), Some(&b"a\x01b=c"[..]));
        assert_eq!(message.get_str(Tag(35)), Ok(Some("B")));
    }

    #[test]
    fn frames_a_message_with_no_body_fields() {
        let message = frame_raw("FIX.4.4", "0", &header(8), empty()).unwrap();

        assert_eq!(
            message.to_string(),
            "8=FIX.4.4|9=30|35=0|49=BUYSIDE|56=VENUE|34=8|10=154"
        );
    }

    #[test]
    fn frames_fields_read_with_another_separator() {
        let bytes = &b"11=ORDER-1|55=ACME|"[..];
        let fields = Tokenizer::default().tokenize_fields(bytes, b'|');
        let read = RawMessage::new(Bytes::from_static(bytes), fields);

        let message = frame_raw("FIX.4.4", "D", &header(7), read).unwrap();

        let expected = frame_raw("FIX.4.4", "D", &header(7), body()).unwrap();
        assert_eq!(message.bytes(), expected.bytes());
    }

    #[test]
    fn rejects_a_field_that_framing_writes() {
        for tag in [
            Tag::BEGIN_STRING,
            Tag::BODY_LENGTH,
            Tag::MSG_TYPE,
            Tag::CHECK_SUM,
        ] {
            let mut writer = FieldWriter::new();
            writer.write_str(tag, "1").unwrap();
            let fields = writer.finish();
            let error = Some(WriteError::ReservedTag { tag });

            assert_eq!(frame_raw("FIX.4.4", "D", &fields, body()).err(), error);
            assert_eq!(frame_raw("FIX.4.4", "D", &header(7), fields).err(), error);
        }
    }

    #[test]
    fn rejects_a_field_that_a_session_writes_among_the_fields() {
        for tag in [34, 43, 49, 52, 56, 90, 91, 122, 369].map(Tag) {
            let mut writer = FieldWriter::new();
            writer.write_str(tag, "1").unwrap();
            let fields = writer.finish();
            let error = Some(WriteError::SessionTag { tag });

            assert!(frame_raw("FIX.4.4", "D", &fields, body()).is_ok());
            assert_eq!(frame_raw("FIX.4.4", "D", &header(7), fields).err(), error);
        }
    }

    #[test]
    fn checks_the_begin_string_and_the_msg_type() {
        let empty_type = frame_raw("FIX.4.4", "", &header(7), body());
        let split_begin = frame_raw("FIX\x014.4", "D", &header(7), body());

        assert_eq!(
            empty_type.err(),
            Some(WriteError::EmptyValue { tag: Tag::MSG_TYPE })
        );
        assert_eq!(
            split_begin.err(),
            Some(WriteError::SeparatorInValue {
                tag: Tag::BEGIN_STRING
            })
        );
    }
}
