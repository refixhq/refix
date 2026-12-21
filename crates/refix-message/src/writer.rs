mod error;
mod frame;
mod session_fields;

use crate::framing::SOH;
use crate::message::RawField;
use crate::{Date, Decimal, Field, MonthYear, RawMessage, Scope, Tag, Time, UtcTimestamp};
use bytes::Bytes;
pub use error::WriteError;
pub use frame::{frame, frame_raw};
pub use session_fields::SessionFields;

const NANOS_PER_SECOND: u64 = 1_000_000_000;
const SECONDS_PER_DAY: u32 = 86_400;

/// The room a writer takes on its first write.
const FIRST_BYTES: usize = 256;
const FIRST_FIELDS: usize = 32;

/// Writes fields and gives them back as a [`RawMessage`].
///
/// The fields are written in the order of the calls.
///
/// ```
/// use refix_message::{Decimal, FieldWriter, Tag};
///
/// let mut body = FieldWriter::new();
/// body.write_str(Tag(11), "ORDER-1")?;
/// body.write_str(Tag(55), "ACME")?;
/// body.write_decimal(Tag(44), Decimal::new(10125, -2));
/// let body = body.finish();
///
/// assert_eq!(body.to_string(), "11=ORDER-1|55=ACME|44=101.25");
/// assert_eq!(body.get_str(Tag(55))?, Some("ACME"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Default)]
pub struct FieldWriter {
    bytes: Vec<u8>,
    fields: Vec<RawField>,
}

impl FieldWriter {
    /// A writer with nothing written.
    ///
    /// It takes room for a small message on its first write.
    pub fn new() -> Self {
        Self::default()
    }

    /// A writer with room for `bytes` bytes and `fields` fields.
    pub fn with_capacity(bytes: usize, fields: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(bytes),
            fields: Vec::with_capacity(fields),
        }
    }

    /// Writes a field with `value` as its bytes.
    ///
    /// An empty value and a value that holds the separator are errors.
    /// Nothing is written for them.
    ///
    /// # Panics
    ///
    /// If the fields written pass 4 GiB.
    pub fn write(&mut self, tag: Tag, value: &[u8]) -> Result<(), WriteError> {
        if value.is_empty() {
            return Err(WriteError::EmptyValue { tag });
        }
        if value.contains(&SOH) {
            return Err(WriteError::SeparatorInValue { tag });
        }
        let value_start = self.begin(tag);
        self.bytes.extend_from_slice(value);
        self.end(tag, value_start);
        Ok(())
    }

    /// Writes a field with `value` as its text.
    ///
    /// Fails and panics as [`write`](Self::write) does.
    pub fn write_str(&mut self, tag: Tag, value: &str) -> Result<(), WriteError> {
        self.write(tag, value.as_bytes())
    }

    /// Writes a multiple-value field with `values`, a space between two of them.
    ///
    /// No values, an empty value, and a value that holds a space or the separator are errors.
    /// Nothing is written for them.
    ///
    /// Panics as [`write`](Self::write) does.
    pub fn write_multiple_values<'a>(
        &mut self,
        tag: Tag,
        values: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), WriteError> {
        let field_start = self.bytes.len();
        let value_start = self.begin(tag);
        let mut written = Err(WriteError::EmptyValue { tag });
        for value in values {
            written = check_one_of_multiple_values(tag, value);
            if written.is_err() {
                break;
            }
            if self.bytes.len() > value_start {
                self.bytes.push(b' ');
            }
            self.bytes.extend_from_slice(value.as_bytes());
        }
        match written {
            Ok(()) => self.end(tag, value_start),
            Err(_) => self.bytes.truncate(field_start),
        }
        written
    }

    /// Writes a field with `value` as an integer.
    ///
    /// Panics as [`write`](Self::write) does.
    pub fn write_int(&mut self, tag: Tag, value: i64) {
        let value_start = self.begin(tag);
        if value < 0 {
            self.bytes.push(b'-');
        }
        let mut buffer = [0; 20];
        self.bytes
            .extend_from_slice(digits(&mut buffer, value.unsigned_abs()));
        self.end(tag, value_start);
    }

    /// Writes a field with `value` as a non-negative integer.
    ///
    /// Panics as [`write`](Self::write) does.
    pub fn write_uint(&mut self, tag: Tag, value: u64) {
        let value_start = self.begin(tag);
        let mut buffer = [0; 20];
        self.bytes.extend_from_slice(digits(&mut buffer, value));
        self.end(tag, value_start);
    }

    /// Writes a field with `Y` for true or `N` for false.
    ///
    /// Panics as [`write`](Self::write) does.
    pub fn write_bool(&mut self, tag: Tag, value: bool) {
        let value_start = self.begin(tag);
        self.bytes.push(if value { b'Y' } else { b'N' });
        self.end(tag, value_start);
    }

    /// Writes a field with `value` as a decimal, keeping its scale.
    ///
    /// A positive exponent is written as zeros, so `Decimal::new(15, 3)` is `15000`.
    /// Panics as [`write`](Self::write) does.
    pub fn write_decimal(&mut self, tag: Tag, value: Decimal) {
        let value_start = self.begin(tag);
        if value.mantissa() < 0 {
            self.bytes.push(b'-');
        }
        let mut buffer = [0; 20];
        let digits = digits(&mut buffer, value.mantissa().unsigned_abs());
        let scale = usize::from(value.exponent().unsigned_abs());
        if value.exponent() >= 0 {
            self.bytes.extend_from_slice(digits);
            self.zeros(scale);
        } else if digits.len() > scale {
            let (whole, fraction) = digits.split_at(digits.len() - scale);
            self.bytes.extend_from_slice(whole);
            self.bytes.push(b'.');
            self.bytes.extend_from_slice(fraction);
        } else {
            self.bytes.extend_from_slice(b"0.");
            self.zeros(scale - digits.len());
            self.bytes.extend_from_slice(digits);
        }
        self.end(tag, value_start);
    }

    /// Writes a field with `value` as a date, such as `20261103`.
    ///
    /// Panics as [`write`](Self::write) does.
    pub fn write_date(&mut self, tag: Tag, value: Date) {
        let value_start = self.begin(tag);
        self.date(value);
        self.end(tag, value_start);
    }

    /// Writes a field with `value` as a time of day, such as `09:30:36.250`.
    ///
    /// The fraction has the digits of the value's precision.
    /// Digits past it are cut, not rounded.
    /// Panics as [`write`](Self::write) does.
    pub fn write_time(&mut self, tag: Tag, value: Time) {
        let value_start = self.begin(tag);
        self.time(value);
        self.end(tag, value_start);
    }

    /// Writes a field with `value` as a UTC timestamp, such as `20261103-09:30:36.250`.
    ///
    /// The fraction has the digits of the value's precision.
    /// Digits past it are cut, not rounded.
    /// Panics as [`write`](Self::write) does.
    pub fn write_utc_timestamp(&mut self, tag: Tag, value: UtcTimestamp) {
        let value_start = self.begin(tag);
        self.date(value.date());
        self.bytes.push(b'-');
        self.time(value.time());
        self.end(tag, value_start);
    }

    /// Writes a field with `value` as a month and year, such as `202612`, `20261218` or `202612w3`.
    ///
    /// Panics as [`write`](Self::write) does.
    pub fn write_month_year(&mut self, tag: Tag, value: MonthYear) {
        let value_start = self.begin(tag);
        self.two_digits(u32::from(value.year() / 100));
        self.two_digits(u32::from(value.year() % 100));
        self.two_digits(u32::from(value.month()));
        if let Some(day) = value.day() {
            self.two_digits(u32::from(day));
        } else if let Some(week) = value.week() {
            self.bytes.extend_from_slice(&[b'w', b'0' + week]);
        }
        self.end(tag, value_start);
    }

    /// Writes a data field after the length field that counts its bytes.
    ///
    /// The value may hold the separator.
    /// An empty value is an error, and nothing is written for it.
    ///
    /// Panics as [`write`](Self::write) does.
    pub fn write_data(
        &mut self,
        length_tag: Tag,
        tag: Tag,
        value: &[u8],
    ) -> Result<(), WriteError> {
        if value.is_empty() {
            return Err(WriteError::EmptyValue { tag });
        }
        let length_start = self.begin(length_tag);
        let mut buffer = [0; 20];
        self.bytes
            .extend_from_slice(digits(&mut buffer, value.len() as u64));
        self.end(length_tag, length_start);
        let value_start = self.begin(tag);
        self.bytes.extend_from_slice(value);
        self.end(tag, value_start);
        Ok(())
    }

    /// Copies a field of a message.
    ///
    /// The value is written as it is, so an empty value stays empty and a data value keeps a
    /// separator it holds.
    ///
    /// A value that holds the separator has to follow the field it followed in its message,
    /// which counts its bytes. Anywhere else it is an error, and nothing is written.
    /// Panics as [`write`](Self::write) does.
    ///
    /// ```
    /// use refix_message::{FieldWriter, Tag};
    ///
    /// let mut order = FieldWriter::new();
    /// order.write_str(Tag(11), "ORDER-1")?;
    /// order.write_str(Tag(1), "ACCOUNT-1")?;
    /// order.write_data(Tag(95), Tag(96), b"a\x01b")?;
    /// let order = order.finish();
    ///
    /// let mut amended = FieldWriter::new();
    /// for field in order.scope().fields() {
    ///     match field.tag() {
    ///         Tag(1) => amended.write_str(Tag(1), "ACCOUNT-2")?,
    ///         _ => amended.copy_field(field)?,
    ///     }
    /// }
    ///
    /// assert_eq!(amended.finish().to_string(), r"11=ORDER-1|1=ACCOUNT-2|95=3|96=a\x01b");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn copy_field(&mut self, field: Field<'_>) -> Result<(), WriteError> {
        self.check_separator(field)?;
        self.copy(field.tag(), field.value());
        Ok(())
    }

    /// Copies every field of `fields`, in the same order.
    ///
    /// The values are written as they are, without the checks of [`write`](Self::write).
    ///
    /// The first value is under the rule of [`copy_field`](Self::copy_field): if it holds the
    /// separator and does not follow the field it followed in its message, it is an error, and
    /// nothing is written.
    /// Panics as [`write`](Self::write) does.
    pub fn copy_fields(&mut self, fields: Scope<'_>) -> Result<(), WriteError> {
        if let Some(first) = fields.fields().next() {
            self.check_separator(first)?;
        }
        self.append(fields, &WrittenSize::of(fields));
        Ok(())
    }

    /// Writes `tag` with a count of zero, for a group whose instances are written next.
    ///
    /// Returns the place of the field, for [`set_count`](Self::set_count).
    pub(crate) fn write_count(&mut self, tag: Tag) -> usize {
        self.write_uint(tag, 0);
        self.fields.len() - 1
    }

    /// Sets the count written at `place`, once the instances of its group are written.
    ///
    /// A count of zero takes the field out. A count of more than one digit moves the fields
    /// written after it.
    pub(crate) fn set_count(&mut self, place: usize, count: u64) {
        let field = self.fields[place];
        if count == 0 {
            self.bytes.truncate(tag_start(field));
            self.fields.truncate(place);
            return;
        }
        let mut buffer = [0; 20];
        let digits = digits(&mut buffer, count);
        let value = field.value_start as usize..field.value_end as usize;
        let added = (digits.len() - value.len()) as u32;
        self.bytes.splice(value, digits.iter().copied());
        self.fields[place].value_end += added;
        for later in &mut self.fields[place + 1..] {
            later.value_start += added;
            later.value_end += added;
        }
        self.check_len();
    }

    /// The tag of the field at `place`, when one is written there.
    pub(crate) fn tag_at(&self, place: usize) -> Option<Tag> {
        self.fields.get(place).map(|field| field.tag)
    }

    /// The place of the field written next.
    pub(crate) fn next_place(&self) -> usize {
        self.fields.len()
    }

    /// Puts the fields of the group instance that starts at `place` in the order of `order`.
    ///
    /// A field that `order` does not list stays behind the one written before it, as the fields
    /// of a group inside the instance stay behind its count.
    pub(crate) fn order_fields(&mut self, place: usize, order: &[Tag]) {
        if in_order(&self.fields[place..], order) {
            return;
        }
        let fields = self.fields.split_off(place);
        let first_byte = tag_start(fields[0]);
        let bytes = self.bytes.split_off(first_byte);
        let mut rank = 0;
        let mut ranked: Vec<(usize, RawField)> = fields
            .into_iter()
            .map(|field| {
                rank = rank_in(order, field.tag).unwrap_or(rank);
                (rank, field)
            })
            .collect();
        ranked.sort_by_key(|(rank, _)| *rank);
        for (_, field) in ranked {
            let start = tag_start(field);
            let moved_to = self.bytes.len();
            // A field ends with the separator after its value.
            let end = field.value_end as usize + 1;
            self.bytes
                .extend_from_slice(&bytes[start - first_byte..end - first_byte]);
            self.fields.push(RawField {
                tag: field.tag,
                value_start: (field.value_start as usize - start + moved_to) as u32,
                value_end: (field.value_end as usize - start + moved_to) as u32,
            });
        }
    }

    /// The fields written, as a message.
    pub fn finish(self) -> RawMessage {
        RawMessage::new(Bytes::from(self.bytes), self.fields)
    }

    /// Writes the tag and `=`, and returns where the value starts.
    fn begin(&mut self, tag: Tag) -> usize {
        if self.bytes.capacity() == 0 {
            self.bytes.reserve(FIRST_BYTES);
            self.fields.reserve(FIRST_FIELDS);
        }
        let mut buffer = [0; 20];
        self.bytes
            .extend_from_slice(digits(&mut buffer, u64::from(tag.0)));
        self.bytes.push(b'=');
        self.bytes.len()
    }

    /// Writes the separator and records the field whose value started at `value_start`.
    fn end(&mut self, tag: Tag, value_start: usize) {
        let value_end = self.bytes.len();
        self.bytes.push(SOH);
        self.check_len();
        self.fields.push(RawField {
            tag,
            value_start: value_start as u32,
            value_end: value_end as u32,
        });
    }

    /// Refuses a value that holds the separator, unless it follows the field it followed in its
    /// message.
    fn check_separator(&self, field: Field<'_>) -> Result<(), WriteError> {
        if field.value().contains(&SOH) && !self.ends_with(field.preceding()) {
            return Err(WriteError::SeparatorInValue { tag: field.tag() });
        }
        Ok(())
    }

    /// Whether the field written last has the tag and the value of `field`.
    fn ends_with(&self, field: Option<Field<'_>>) -> bool {
        let (Some(last), Some(field)) = (self.fields.last(), field) else {
            return false;
        };
        let value = &self.bytes[last.value_start as usize..last.value_end as usize];
        last.tag == field.tag() && value == field.value()
    }

    /// Writes `fields`, which take `size` when written.
    fn append(&mut self, fields: Scope<'_>, size: &WrittenSize) {
        self.bytes.reserve(size.len);
        if !size.bytes_match {
            for field in fields.fields() {
                self.copy(field.tag(), field.value());
            }
            return;
        }
        let from = fields.first_byte();
        let to = self.bytes.len();
        self.bytes
            .extend_from_slice(&fields.message_bytes()[from..from + size.len]);
        self.check_len();
        let moved = fields.raw_fields().iter().map(|field| RawField {
            tag: field.tag,
            value_start: field.value_start - from as u32 + to as u32,
            value_end: field.value_end - from as u32 + to as u32,
        });
        self.fields.extend(moved);
    }

    /// Writes a field with `value` as it is.
    fn copy(&mut self, tag: Tag, value: &[u8]) {
        let value_start = self.begin(tag);
        self.bytes.extend_from_slice(value);
        self.end(tag, value_start);
    }

    fn check_len(&self) {
        assert!(
            self.bytes.len() <= u32::MAX as usize,
            "the fields written pass 4 GiB"
        );
    }

    fn zeros(&mut self, count: usize) {
        self.bytes.resize(self.bytes.len() + count, b'0');
    }

    fn date(&mut self, date: Date) {
        self.two_digits(u32::from(date.year() / 100));
        self.two_digits(u32::from(date.year() % 100));
        self.two_digits(u32::from(date.month()));
        self.two_digits(u32::from(date.day()));
    }

    fn time(&mut self, time: Time) {
        let nanos = time.nanos_since_midnight() as u64;
        let seconds = (nanos / NANOS_PER_SECOND) as u32;
        // The second after 23:59:59 is a leap second.
        let (hour, minute, second) = if seconds == SECONDS_PER_DAY {
            (23, 59, 60)
        } else {
            (seconds / 3_600, seconds / 60 % 60, seconds % 60)
        };
        self.two_digits(hour);
        self.bytes.push(b':');
        self.two_digits(minute);
        self.bytes.push(b':');
        self.two_digits(second);

        let count = usize::from(time.precision().fraction_digits());
        if count > 0 {
            let mut fraction = [b'0'; 9];
            let mut rest = nanos % NANOS_PER_SECOND;
            for digit in fraction.iter_mut().rev() {
                *digit = b'0' + (rest % 10) as u8;
                rest /= 10;
            }
            self.bytes.push(b'.');
            self.bytes.extend_from_slice(&fraction[..count]);
        }
    }

    fn two_digits(&mut self, number: u32) {
        self.bytes
            .extend_from_slice(&[b'0' + (number / 10) as u8, b'0' + (number % 10) as u8]);
    }
}

/// The size of a scope's fields when written.
struct WrittenSize {
    /// The count of bytes they take.
    len: usize,
    /// Whether the scope's own bytes are exactly those bytes, so they can be copied.
    bytes_match: bool,
}

impl WrittenSize {
    fn of(fields: Scope<'_>) -> Self {
        let bytes = fields.message_bytes();
        let from = fields.first_byte();
        let mut len = 0;
        let mut bytes_match = !fields.raw_fields().is_empty();
        for field in fields.raw_fields() {
            let tag_width = field
                .tag
                .0
                .checked_ilog10()
                .map_or(1, |log| log as usize + 1);
            let value_start = len + tag_width + 1;
            let value_end = value_start + (field.value_end - field.value_start) as usize;
            bytes_match &= field.value_start as usize == from + value_start
                && bytes.get(from + value_end) == Some(&SOH);
            len = value_end + 1;
        }
        Self { len, bytes_match }
    }
}

/// The place of `tag` in `order`, when it is listed.
fn rank_in(order: &[Tag], tag: Tag) -> Option<usize> {
    order.iter().position(|listed| *listed == tag)
}

/// Whether `fields` are in the order of `order`.
///
/// A field that `order` does not list is in order anywhere.
fn in_order(fields: &[RawField], order: &[Tag]) -> bool {
    // The fields so far are in order up to this place of `order`.
    let mut reached = 0;
    for field in fields {
        if let Some(ahead) = rank_in(&order[reached..], field.tag) {
            reached += ahead;
        } else if order[..reached].contains(&field.tag) {
            return false;
        }
    }
    true
}

/// Where the tag of a written field starts.
fn tag_start(field: RawField) -> usize {
    let mut buffer = [0; 20];
    let tag_and_equals = digits(&mut buffer, u64::from(field.tag.0)).len() + 1;
    field.value_start as usize - tag_and_equals
}

/// The decimal digits of `number`, written at the end of `buffer`.
fn digits(buffer: &mut [u8; 20], mut number: u64) -> &[u8] {
    let mut start = buffer.len();
    loop {
        start -= 1;
        buffer[start] = b'0' + (number % 10) as u8;
        number /= 10;
        if number == 0 {
            return &buffer[start..];
        }
    }
}

/// Checks one of the values of a multiple-value field, which a space parts from the next.
fn check_one_of_multiple_values(tag: Tag, value: &str) -> Result<(), WriteError> {
    if value.is_empty() {
        return Err(WriteError::EmptyValue { tag });
    }
    if value.contains(' ') {
        return Err(WriteError::SpaceInValue { tag });
    }
    if value.as_bytes().contains(&SOH) {
        return Err(WriteError::SeparatorInValue { tag });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GroupTable, KnownTags, TimePrecision, Tokenizer};

    /// The fields of `bytes`, each ended by `separator`.
    fn read(bytes: &'static [u8], separator: u8) -> RawMessage {
        let fields = Tokenizer::default().tokenize_fields(bytes, separator);
        RawMessage::new(Bytes::from_static(bytes), fields)
    }

    #[test]
    fn writes_fields_in_the_order_of_the_calls() {
        let mut writer = FieldWriter::new();
        writer.write_str(Tag(453), "2").unwrap();
        writer.write_str(Tag(448), "AL").unwrap();
        writer.write(Tag(448), b"BX").unwrap();

        let message = writer.finish();

        assert_eq!(message.bytes().as_ref(), b"453=2\x01448=AL\x01448=BX\x01");
        let entries: Vec<_> = message.entries().collect();
        assert_eq!(
            entries,
            [
                (Tag(453), &b"2"[..]),
                (Tag(448), &b"AL"[..]),
                (Tag(448), &b"BX"[..])
            ]
        );
    }

    #[test]
    fn written_fields_read_back_through_the_getters() {
        let mut writer = FieldWriter::with_capacity(32, 2);
        writer.write_str(Tag(11), "ORDER-1").unwrap();
        writer.write_str(Tag(4_294_967_295), "100").unwrap();

        let message = writer.finish();

        assert_eq!(message.get_str(Tag(11)), Ok(Some("ORDER-1")));
        assert_eq!(message.get_int(Tag(4_294_967_295)), Ok(Some(100)));
        assert_eq!(message.get(Tag(55)), None);
    }

    #[test]
    fn a_writer_with_nothing_written_finishes_with_no_fields() {
        let message = FieldWriter::new().finish();

        assert!(message.bytes().is_empty());
        assert_eq!(message.entries().count(), 0);
    }

    #[test]
    fn takes_room_on_the_first_write() {
        let mut writer = FieldWriter::new();
        assert_eq!(writer.bytes.capacity(), 0);

        writer.write_int(Tag(34), 7);

        assert!(writer.bytes.capacity() >= FIRST_BYTES);
        assert!(writer.fields.capacity() >= FIRST_FIELDS);
    }

    #[test]
    fn rejects_an_empty_value_and_writes_nothing() {
        let mut writer = FieldWriter::new();
        writer.write_str(Tag(11), "ORDER-1").unwrap();

        let result = writer.write_str(Tag(58), "");

        assert_eq!(result, Err(WriteError::EmptyValue { tag: Tag(58) }));
        assert_eq!(writer.finish().bytes().as_ref(), b"11=ORDER-1\x01");
    }

    #[test]
    fn rejects_a_value_holding_the_separator_and_writes_nothing() {
        let mut writer = FieldWriter::new();
        writer.write_str(Tag(11), "ORDER-1").unwrap();

        let result = writer.write(Tag(58), b"late\x0110=000");

        assert_eq!(result, Err(WriteError::SeparatorInValue { tag: Tag(58) }));
        assert_eq!(writer.finish().bytes().as_ref(), b"11=ORDER-1\x01");
    }

    #[test]
    fn writes_multiple_values_with_a_space_between_them() {
        let mut writer = FieldWriter::new();
        writer.write_multiple_values(Tag(18), ["1", "6"]).unwrap();
        writer.write_multiple_values(Tag(277), ["A"]).unwrap();

        let message = writer.finish();

        assert_eq!(message.bytes().as_ref(), b"18=1 6\x01277=A\x01");
        let values = message.get_multiple_values::<&str>(Tag(18)).unwrap();
        assert_eq!(values.unwrap().iter().collect::<Vec<_>>(), ["1", "6"]);
    }

    #[test]
    fn rejects_multiple_values_that_cannot_be_told_apart_and_writes_nothing() {
        let cases: [(&[&str], WriteError); 4] = [
            (&[], WriteError::EmptyValue { tag: Tag(18) }),
            (&["1", ""], WriteError::EmptyValue { tag: Tag(18) }),
            (&["1", "2 3"], WriteError::SpaceInValue { tag: Tag(18) }),
            (
                &["1", "2\x013"],
                WriteError::SeparatorInValue { tag: Tag(18) },
            ),
        ];
        for (values, refused) in cases {
            let mut writer = FieldWriter::new();
            writer.write_str(Tag(11), "ORDER-1").unwrap();

            let result = writer.write_multiple_values(Tag(18), values.iter().copied());

            assert_eq!(result, Err(refused));
            assert_eq!(writer.finish().bytes().as_ref(), b"11=ORDER-1\x01");
        }
    }

    #[test]
    fn writes_an_integer_that_reads_back() {
        for value in [0, 7, 100, -5, i64::MAX, i64::MIN] {
            let mut writer = FieldWriter::new();
            writer.write_int(Tag(38), value);

            let message = writer.finish();

            assert_eq!(message.get_str(Tag(38)), Ok(Some(&*value.to_string())));
            assert_eq!(message.get_int(Tag(38)), Ok(Some(value)));
        }
    }

    #[test]
    fn writes_an_unsigned_integer_that_reads_back() {
        for value in [0, 7, u64::MAX] {
            let mut writer = FieldWriter::new();
            writer.write_uint(Tag(34), value);

            let message = writer.finish();

            assert_eq!(message.get_uint(Tag(34)), Ok(Some(value)));
        }
    }

    #[test]
    fn writes_a_boolean_as_y_or_n() {
        let mut writer = FieldWriter::new();
        writer.write_bool(Tag(43), true);
        writer.write_bool(Tag(97), false);

        let message = writer.finish();

        assert_eq!(message.bytes().as_ref(), b"43=Y\x0197=N\x01");
        assert_eq!(message.get_bool(Tag(43)), Ok(Some(true)));
        assert_eq!(message.get_bool(Tag(97)), Ok(Some(false)));
    }

    #[test]
    fn writes_a_decimal_with_its_scale() {
        let cases = [
            (Decimal::new(10125, -2), "101.25"),
            (Decimal::new(150, -2), "1.50"),
            (Decimal::new(-5, -3), "-0.005"),
            (Decimal::new(5, -1), "0.5"),
            (Decimal::new(0, -2), "0.00"),
            (Decimal::new(23, 0), "23"),
            (Decimal::new(-15, 3), "-15000"),
            (Decimal::new(i64::MIN, -19), "-0.9223372036854775808"),
        ];
        for (value, expected) in cases {
            let mut writer = FieldWriter::new();
            writer.write_decimal(Tag(44), value);

            let message = writer.finish();

            assert_eq!(message.get_str(Tag(44)), Ok(Some(expected)));
            assert_eq!(value.to_string(), expected);
        }
    }

    #[test]
    fn a_written_decimal_reads_back_with_the_same_scale() {
        let mut writer = FieldWriter::new();
        writer.write_decimal(Tag(44), Decimal::new(150, -2));

        let read = writer.finish().get_decimal(Tag(44)).unwrap().unwrap();

        assert_eq!((read.mantissa(), read.exponent()), (150, -2));
    }

    #[test]
    fn writes_the_widest_exponents() {
        let mut writer = FieldWriter::new();
        writer.write_decimal(Tag(44), Decimal::new(1, i8::MAX));
        writer.write_decimal(Tag(31), Decimal::new(1, i8::MIN));

        let message = writer.finish();

        let large = format!("1{}", "0".repeat(127));
        let small = format!("0.{}1", "0".repeat(127));
        assert_eq!(message.get_str(Tag(44)), Ok(Some(&*large)));
        assert_eq!(message.get_str(Tag(31)), Ok(Some(&*small)));
    }

    #[test]
    fn writes_a_date_that_reads_back() {
        let date = Date::new(2026, 11, 3).unwrap();
        let mut writer = FieldWriter::new();
        writer.write_date(Tag(75), date);

        let message = writer.finish();

        assert_eq!(message.get_str(Tag(75)), Ok(Some("20261103")));
        assert_eq!(message.get_date(Tag(75)), Ok(Some(date)));
    }

    #[test]
    fn writes_a_time_with_the_digits_of_its_precision() {
        let tenths = TimePrecision::from_fraction_digits(1).unwrap();
        let cases = [
            (TimePrecision::SECONDS, "09:30:36"),
            (tenths, "09:30:36.2"),
            (TimePrecision::MILLIS, "09:30:36.250"),
            (TimePrecision::MICROS, "09:30:36.250999"),
            (TimePrecision::NANOS, "09:30:36.250999999"),
        ];
        for (precision, expected) in cases {
            let time = Time::new(34_236_250_999_999, precision).unwrap();
            let mut writer = FieldWriter::new();
            writer.write_time(Tag(273), time);

            let message = writer.finish();

            assert_eq!(message.get_str(Tag(273)), Ok(Some(expected)));
            let read = message.get_time(Tag(273)).unwrap().unwrap();
            assert_eq!(read.precision(), precision);
        }
    }

    #[test]
    fn writes_a_leap_second_that_reads_back() {
        let time = Time::new(86_400_500_000_000, TimePrecision::MILLIS).unwrap();
        let mut writer = FieldWriter::new();
        writer.write_time(Tag(273), time);

        let message = writer.finish();

        assert_eq!(message.get_str(Tag(273)), Ok(Some("23:59:60.500")));
        assert_eq!(message.get_time(Tag(273)), Ok(Some(time)));
    }

    #[test]
    fn writes_a_utc_timestamp_that_reads_back() {
        let stamp = UtcTimestamp::new(1_793_370_591_123_456_000, TimePrecision::MICROS);
        let mut writer = FieldWriter::new();
        writer.write_utc_timestamp(Tag(60), stamp);

        let message = writer.finish();

        assert_eq!(
            message.get_str(Tag(60)),
            Ok(Some("20261030-14:29:51.123456"))
        );
        let read = message.get_utc_timestamp(Tag(60)).unwrap().unwrap();
        assert_eq!(read.unix_nanos(), stamp.unix_nanos());
        assert_eq!(read.precision(), TimePrecision::MICROS);
    }

    #[test]
    fn writes_a_utc_timestamp_before_1970() {
        let mut writer = FieldWriter::new();
        writer.write_utc_timestamp(Tag(60), UtcTimestamp::new(-1, TimePrecision::NANOS));

        let message = writer.finish();

        assert_eq!(
            message.get_str(Tag(60)),
            Ok(Some("19691231-23:59:59.999999999"))
        );
    }

    #[test]
    fn writes_a_month_year_in_each_form() {
        let cases = [
            (MonthYear::new(2026, 12).unwrap(), "202612"),
            (MonthYear::with_day(2026, 12, 18).unwrap(), "20261218"),
            (MonthYear::with_week(2026, 12, 3).unwrap(), "202612w3"),
        ];
        for (value, expected) in cases {
            let mut writer = FieldWriter::new();
            writer.write_month_year(Tag(200), value);

            let message = writer.finish();

            assert_eq!(message.get_str(Tag(200)), Ok(Some(expected)));
            assert_eq!(message.get_month_year(Tag(200)), Ok(Some(value)));
        }
    }

    #[test]
    fn writes_the_length_before_a_data_field() {
        let mut writer = FieldWriter::new();
        writer.write_data(Tag(95), Tag(96), b"a\x01b=c").unwrap();

        let message = writer.finish();

        assert_eq!(message.bytes().as_ref(), b"95=5\x0196=a\x01b=c\x01");
        assert_eq!(message.get_int(Tag(95)), Ok(Some(5)));
        assert_eq!(message.get(Tag(96)), Some(&b"a\x01b=c"[..]));
    }

    #[test]
    fn rejects_an_empty_data_value_and_writes_nothing() {
        let mut writer = FieldWriter::new();

        let result = writer.write_data(Tag(95), Tag(96), b"");

        assert_eq!(result, Err(WriteError::EmptyValue { tag: Tag(96) }));
        assert!(writer.finish().bytes().is_empty());
    }

    #[test]
    fn copies_the_fields_of_a_written_message_after_its_own() {
        let mut instrument = FieldWriter::new();
        instrument.write_str(Tag(55), "ACME").unwrap();
        instrument
            .write_data(Tag(350), Tag(351), b"a\x01b")
            .unwrap();
        let instrument = instrument.finish();
        let mut writer = FieldWriter::new();
        writer.write_str(Tag(11), "ORDER-1").unwrap();
        writer.copy_fields(instrument.scope()).unwrap();
        writer.write_int(Tag(38), 100);

        let message = writer.finish();

        assert_eq!(
            message.bytes().as_ref(),
            b"11=ORDER-1\x0155=ACME\x01350=3\x01351=a\x01b\x0138=100\x01"
        );
        assert_eq!(message.get_str(Tag(55)), Ok(Some("ACME")));
        assert_eq!(message.get(Tag(351)), Some(&b"a\x01b"[..]));
        assert_eq!(message.get_int(Tag(38)), Ok(Some(100)));
    }

    #[test]
    fn copies_a_data_field_of_another_message_after_its_length() {
        let mut signed = FieldWriter::new();
        signed.write_str(Tag(58), "signed").unwrap();
        signed.write_data(Tag(95), Tag(96), b"a\x01b").unwrap();
        let signed = signed.finish();
        let mut writer = FieldWriter::new();
        for field in signed.scope().fields().skip(1) {
            writer.copy_field(field).unwrap();
        }

        let message = writer.finish();

        assert_eq!(message.bytes().as_ref(), b"95=3\x0196=a\x01b\x01");
        assert_eq!(message.get(Tag(96)), Some(&b"a\x01b"[..]));
    }

    #[test]
    fn rejects_a_data_field_without_its_length_and_writes_nothing() {
        let mut signed = FieldWriter::new();
        signed.write_str(Tag(58), "signed").unwrap();
        signed.write_data(Tag(95), Tag(96), b"a\x01b").unwrap();
        let signed = signed.finish();
        let mut writer = FieldWriter::new();
        let mut results = Vec::new();
        for field in signed.scope().fields() {
            if field.tag() != Tag(95) {
                results.push(writer.copy_field(field));
            }
        }

        let error = WriteError::SeparatorInValue { tag: Tag(96) };
        assert_eq!(results, [Ok(()), Err(error)]);
        assert_eq!(writer.finish().bytes().as_ref(), b"58=signed\x01");
    }

    #[test]
    fn copies_fields_read_with_another_separator_with_its_own() {
        let read = read(b"55=ACME|48=US0000000001|", b'|');
        let mut writer = FieldWriter::new();
        writer.write_str(Tag(11), "ORDER-1").unwrap();
        writer.copy_fields(read.scope()).unwrap();

        let message = writer.finish();

        assert_eq!(
            message.bytes().as_ref(),
            b"11=ORDER-1\x0155=ACME\x0148=US0000000001\x01"
        );
        assert_eq!(message.get_str(Tag(48)), Ok(Some("US0000000001")));
    }

    #[test]
    fn copies_a_tag_without_the_leading_zero_it_was_read_with() {
        let read = read(b"55=ACME\x01049=X\x01", SOH);
        let mut writer = FieldWriter::new();
        writer.copy_fields(read.scope()).unwrap();

        let message = writer.finish();

        assert_eq!(message.bytes().as_ref(), b"55=ACME\x0149=X\x01");
    }

    const PARTIES: GroupTable<'static> =
        GroupTable::new(Tag(453), Tag(448), &[Tag(448), Tag(452)], &[]);

    #[test]
    fn copies_one_instance_of_a_group_that_was_read() {
        let read = read(
            b"11=ORDER-1\x01453=2\x01448=AL\x01452=1\x01448=BO\x01452=3\x0154=1\x01",
            SOH,
        );
        let known = KnownTags::new(&[Tag(11), Tag(54), Tag(448), Tag(452), Tag(453)]);
        let parties = read.scope().walk_group(&PARTIES, &known).unwrap();
        let mut writer = FieldWriter::new();
        writer.write_int(Tag(453), 1);
        writer.copy_fields(parties.instances()[1]).unwrap();

        let message = writer.finish();

        assert_eq!(message.bytes().as_ref(), b"453=1\x01448=BO\x01452=3\x01");
        assert_eq!(message.get_int(Tag(452)), Ok(Some(3)));
    }

    #[test]
    fn copies_one_instance_read_with_another_separator() {
        let read = read(b"453=2|448=AL|452=1|448=BO|452=3", b'|');
        let known = KnownTags::new(&[Tag(448), Tag(452), Tag(453)]);
        let parties = read.scope().walk_group(&PARTIES, &known).unwrap();
        let mut writer = FieldWriter::new();
        writer.copy_fields(parties.instances()[1]).unwrap();

        let message = writer.finish();

        assert_eq!(message.bytes().as_ref(), b"448=BO\x01452=3\x01");
    }

    #[test]
    fn copies_nothing_for_a_scope_without_fields() {
        let read = read(b"55=ACME", SOH);
        let end = read.scope().end();
        let mut writer = FieldWriter::new();
        writer
            .copy_fields(read.scope_between(end, end).unwrap())
            .unwrap();

        assert!(writer.finish().bytes().is_empty());
    }

    #[test]
    fn copies_a_scope_that_starts_at_a_data_field_after_its_length() {
        let mut signed = FieldWriter::new();
        signed.write_data(Tag(95), Tag(96), b"a\x01b").unwrap();
        signed.write_str(Tag(58), "signed").unwrap();
        let signed = signed.finish();
        let (start, end) = (signed.scope().start(), signed.scope().end());
        let mut writer = FieldWriter::new();
        writer.write_int(Tag(95), 3);
        writer
            .copy_fields(signed.scope_between(start.next(), end).unwrap())
            .unwrap();

        let message = writer.finish();

        assert_eq!(
            message.bytes().as_ref(),
            b"95=3\x0196=a\x01b\x0158=signed\x01"
        );
        assert_eq!(message.get_str(Tag(58)), Ok(Some("signed")));
    }

    #[test]
    fn rejects_a_scope_that_starts_at_a_data_field_without_its_length() {
        let mut signed = FieldWriter::new();
        signed.write_data(Tag(95), Tag(96), b"a\x01b").unwrap();
        signed.write_str(Tag(58), "signed").unwrap();
        let signed = signed.finish();
        let (start, end) = (signed.scope().start(), signed.scope().end());
        let mut writer = FieldWriter::new();
        writer.write_str(Tag(11), "ORDER-1").unwrap();

        let result = writer.copy_fields(signed.scope_between(start.next(), end).unwrap());

        assert_eq!(result, Err(WriteError::SeparatorInValue { tag: Tag(96) }));
        assert_eq!(writer.finish().bytes().as_ref(), b"11=ORDER-1\x01");
    }
}
