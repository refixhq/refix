use crate::{
    Date, Decimal, FieldWriter, IntoOption, KnownTags, MonthYear, RawMessage, Scope, Tag, Time,
    UtcTimestamp, WriteError,
};

/// Writes the fields of a message for a generated builder.
///
/// A field or a group that cannot be written is not refused where it is given. The first one
/// is kept, and [`MessageBuilder::finish`] returns it.
#[derive(Debug, Default)]
pub struct MessageBuilder {
    /// The fields written so far.
    writer: FieldWriter,
    /// The first field or group that could not be written.
    refused: Option<WriteError>,
}

impl MessageBuilder {
    /// Creates a builder with no fields.
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes a field with `value` as it is, when there is one.
    pub fn write<'a>(&mut self, tag: Tag, value: impl IntoOption<&'a [u8]>) {
        if let Some(value) = value.into_option() {
            let written = self.writer.write(tag, value);
            self.keep(written);
        }
    }

    /// Writes a field with `value` as text, when there is one.
    pub fn write_str<'a>(&mut self, tag: Tag, value: impl IntoOption<&'a str>) {
        if let Some(value) = value.into_option() {
            let written = self.writer.write_str(tag, value);
            self.keep(written);
        }
    }

    /// Writes a field with `value` as an integer, when there is one.
    pub fn write_int(&mut self, tag: Tag, value: impl IntoOption<i64>) {
        if let Some(value) = value.into_option() {
            self.writer.write_int(tag, value);
        }
    }

    /// Writes a field with `value` as an integer that is not negative, when there is one.
    pub fn write_uint(&mut self, tag: Tag, value: impl IntoOption<u64>) {
        if let Some(value) = value.into_option() {
            self.writer.write_uint(tag, value);
        }
    }

    /// Writes a field with `value` as `Y` or `N`, when there is one.
    pub fn write_bool(&mut self, tag: Tag, value: impl IntoOption<bool>) {
        if let Some(value) = value.into_option() {
            self.writer.write_bool(tag, value);
        }
    }

    /// Writes a field with `value` as a decimal, when there is one.
    pub fn write_decimal(&mut self, tag: Tag, value: impl IntoOption<Decimal>) {
        if let Some(value) = value.into_option() {
            self.writer.write_decimal(tag, value);
        }
    }

    /// Writes a field with `value` as a date, when there is one.
    pub fn write_date(&mut self, tag: Tag, value: impl IntoOption<Date>) {
        if let Some(value) = value.into_option() {
            self.writer.write_date(tag, value);
        }
    }

    /// Writes a field with `value` as a time of day, when there is one.
    pub fn write_time(&mut self, tag: Tag, value: impl IntoOption<Time>) {
        if let Some(value) = value.into_option() {
            self.writer.write_time(tag, value);
        }
    }

    /// Writes a field with `value` as a UTC timestamp, when there is one.
    pub fn write_utc_timestamp(&mut self, tag: Tag, value: impl IntoOption<UtcTimestamp>) {
        if let Some(value) = value.into_option() {
            self.writer.write_utc_timestamp(tag, value);
        }
    }

    /// Writes a field with `value` as a month and year, when there is one.
    pub fn write_month_year(&mut self, tag: Tag, value: impl IntoOption<MonthYear>) {
        if let Some(value) = value.into_option() {
            self.writer.write_month_year(tag, value);
        }
    }

    /// Writes `value` as a data field, after the field that counts its bytes, when there is one.
    pub fn write_data<'a>(&mut self, length_tag: Tag, tag: Tag, value: impl IntoOption<&'a [u8]>) {
        if let Some(value) = value.into_option() {
            let written = self.writer.write_data(length_tag, tag, value);
            self.keep(written);
        }
    }

    /// Writes a multiple-value field with `values`, when they are given, each as the text that
    /// `text` gives for it.
    ///
    /// A slice with no values is refused, as an empty value is.
    pub fn write_multiple_values<'a, T: Copy + 'a>(
        &mut self,
        tag: Tag,
        values: impl IntoOption<&'a [T]>,
        text: impl Fn(T) -> &'a str,
    ) {
        if let Some(values) = values.into_option() {
            let values = values.iter().copied().map(text);
            let written = self.writer.write_multiple_values(tag, values);
            self.keep(written);
        }
    }

    /// Copies the fields whose tags are in `known`, except those that framing or a session writes.
    pub fn copy_known(&mut self, fields: Scope<'_>, known: &KnownTags<'_>) {
        for field in fields.fields() {
            let tag = field.tag();
            if known.contains(tag) && !tag.is_framing() && !tag.is_session() {
                let written = self.writer.copy_field(field);
                self.keep(written);
            }
        }
    }

    /// Begins a group counted by `count_tag`.
    ///
    /// The instances are written through the [`GroupBuilder`], which writes the count when it is
    /// finished.
    ///
    /// `order` lists the tags of an instance, in the order they are written in. The first of them
    /// is the delimiter, which starts an instance.
    ///
    /// # Panics
    ///
    /// If `order` is empty.
    pub fn begin_group(&mut self, count_tag: Tag, order: &'static [Tag]) -> GroupBuilder<'_> {
        assert!(
            !order.is_empty(),
            "a group's order starts with its delimiter"
        );
        let count_place = self.writer.write_count(count_tag);
        GroupBuilder {
            builder: self,
            count_tag,
            count_place,
            count: 0,
            order,
            instance_place: count_place + 1,
        }
    }

    /// Returns the fields as a message, or the first field or group that could not be written.
    pub fn finish(self) -> Result<RawMessage, WriteError> {
        match self.refused {
            Some(refused) => Err(refused),
            None => Ok(self.writer.finish()),
        }
    }

    /// Keeps the error of `written` when it is the first.
    fn keep(&mut self, written: Result<(), WriteError>) {
        if let Err(refused) = written {
            self.refused.get_or_insert(refused);
        }
    }
}

/// Writes the instances of a group for a generated builder, and counts them.
///
/// The fields of an instance may be written in any order. They are put in the order of the
/// group when the next instance begins, or when the group is finished. An instance that does
/// not hold the delimiter once is refused then.
#[derive(Debug)]
#[must_use = "the count is written by `finish`"]
pub struct GroupBuilder<'a> {
    builder: &'a mut MessageBuilder,
    /// The tag of the count field.
    count_tag: Tag,
    /// The place of the count field.
    count_place: usize,
    /// The instances begun so far.
    count: u64,
    /// The tags of an instance, in the order they are written in.
    order: &'static [Tag],
    /// The place of the first field of the instance being written.
    instance_place: usize,
}

impl GroupBuilder<'_> {
    /// Begins the next instance and returns the builder its fields are written to.
    pub fn begin_instance(&mut self) -> &mut MessageBuilder {
        self.end_instance();
        self.count += 1;
        self.instance_place = self.builder.writer.next_place();
        self.builder
    }

    /// Writes the count. A group with no instances is left out.
    pub fn finish(mut self) {
        self.end_instance();
        self.builder.writer.set_count(self.count_place, self.count);
    }

    /// Writes the count of a required group.
    ///
    /// With no instances, the group is refused.
    pub fn finish_required(self) {
        if self.count == 0 {
            let empty = WriteError::EmptyGroup {
                tag: self.count_tag,
            };
            self.builder.keep(Err(empty));
        }
        self.finish();
    }

    /// Ends the instance being written.
    ///
    /// Its fields are put in order, and it is refused unless it then holds the delimiter once.
    fn end_instance(&mut self) {
        if self.count == 0 {
            return;
        }
        let delimiter = self.order[0];
        let writer = &mut self.builder.writer;
        writer.order_fields(self.instance_place, self.order);
        // In order, the delimiter is the first field, and a second one follows it.
        let held = if writer.tag_at(self.instance_place) != Some(delimiter) {
            Err(WriteError::MissingDelimiter { tag: delimiter })
        } else if writer.tag_at(self.instance_place + 1) == Some(delimiter) {
            Err(WriteError::RepeatedDelimiter { tag: delimiter })
        } else {
            Ok(())
        };
        self.builder.keep(held);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finishes_with_the_fields_in_the_order_written() {
        let mut builder = MessageBuilder::new();
        builder.write_str(Tag(11), "ORDER-1");
        builder.write_int(Tag(38), 100);

        let message = builder.finish().unwrap();

        assert_eq!(message.to_string(), "11=ORDER-1|38=100");
    }

    #[test]
    fn finishes_with_the_first_value_that_could_not_be_written() {
        let mut builder = MessageBuilder::new();
        builder.write_str(Tag(11), "ORDER-1");
        builder.write_str(Tag(55), "");
        builder.write_str(Tag(1), "A\x01B");

        let refused = builder.finish().err();

        assert_eq!(refused, Some(WriteError::EmptyValue { tag: Tag(55) }));
    }

    #[test]
    fn writes_multiple_values_as_the_text_of_each() {
        let mut builder = MessageBuilder::new();
        builder.write_multiple_values(Tag(18), &[1_u8, 6], |value| match value {
            1 => "one",
            _ => "other",
        });
        builder.write_multiple_values(Tag(277), None::<&[&str]>, |value| value);

        let message = builder.finish().unwrap();

        assert_eq!(message.to_string(), "18=one other");
    }

    #[test]
    fn finishes_with_the_error_of_no_values() {
        let mut builder = MessageBuilder::new();
        builder.write_multiple_values(Tag(18), &[] as &[&str], |value| value);

        let refused = builder.finish().err();

        assert_eq!(refused, Some(WriteError::EmptyValue { tag: Tag(18) }));
    }

    #[test]
    fn writes_nothing_for_none() {
        let mut builder = MessageBuilder::new();
        builder.write_str(Tag(11), "ORDER-1");
        builder.write_str(Tag(1), None);
        builder.write_int(Tag(38), None);
        builder.write_int(Tag(111), Some(50));

        let message = builder.finish().unwrap();

        assert_eq!(message.to_string(), "11=ORDER-1|111=50");
    }

    /// A received message with fields that framing and a session wrote.
    fn received() -> RawMessage {
        let mut writer = FieldWriter::new();
        writer.write_str(Tag(35), "8").unwrap();
        writer.write_str(Tag(49), "VENUE").unwrap();
        writer.write_str(Tag(115), "CLIENT-7").unwrap();
        writer.write_str(Tag(55), "ACME").unwrap();
        writer.write_data(Tag(354), Tag(355), b"a\x01b").unwrap();
        writer.finish()
    }

    #[test]
    fn copies_the_known_fields_that_an_application_gives() {
        let received = received();
        let known = KnownTags::new(&[Tag(35), Tag(49), Tag(115)]);
        let mut builder = MessageBuilder::new();
        builder.write_str(Tag(11), "ORDER-1");
        builder.copy_known(received.scope(), &known);

        let message = builder.finish().unwrap();

        assert_eq!(message.to_string(), "11=ORDER-1|115=CLIENT-7");
    }

    #[test]
    fn copies_a_data_field_with_its_length() {
        let received = received();
        let known = KnownTags::new(&[Tag(354), Tag(355)]);
        let mut builder = MessageBuilder::new();
        builder.copy_known(received.scope(), &known);

        let message = builder.finish().unwrap();

        assert_eq!(message.to_string(), r"354=3|355=a\x01b");
    }

    #[test]
    fn writes_the_count_of_a_group_before_its_instances() {
        let mut builder = MessageBuilder::new();
        let mut group = builder.begin_group(Tag(453), &[Tag(448), Tag(452)]);
        group.begin_instance().write_str(Tag(448), "FIRM-A");
        group.begin_instance().write_str(Tag(448), "FIRM-B");
        group.finish();
        builder.write_str(Tag(58), "after");

        let message = builder.finish().unwrap();

        assert_eq!(message.to_string(), "453=2|448=FIRM-A|448=FIRM-B|58=after");
    }

    #[test]
    fn leaves_out_a_group_with_no_instances() {
        let mut builder = MessageBuilder::new();
        builder.write_str(Tag(11), "ORDER-1");
        builder.begin_group(Tag(453), &[Tag(448)]).finish();
        builder.write_str(Tag(58), "after");

        let message = builder.finish().unwrap();

        assert_eq!(message.to_string(), "11=ORDER-1|58=after");
    }

    #[test]
    fn refuses_a_required_group_with_no_instances() {
        let mut builder = MessageBuilder::new();
        builder.begin_group(Tag(453), &[Tag(448)]).finish_required();

        let refused = builder.finish().err();

        assert_eq!(refused, Some(WriteError::EmptyGroup { tag: Tag(453) }));
    }

    #[test]
    fn fields_read_back_after_a_count_of_two_digits() {
        let mut builder = MessageBuilder::new();
        let mut group = builder.begin_group(Tag(453), &[Tag(452)]);
        for party in 0..10 {
            group.begin_instance().write_int(Tag(452), party);
        }
        group.finish();
        builder.write_str(Tag(58), "after");

        let message = builder.finish().unwrap();

        assert_eq!(message.get_int(Tag(453)), Ok(Some(10)));
        assert_eq!(message.get_int(Tag(452)), Ok(Some(0)));
        assert_eq!(message.get_str(Tag(58)), Ok(Some("after")));
    }

    #[test]
    fn counts_a_group_inside_an_instance() {
        let mut builder = MessageBuilder::new();
        let mut parties = builder.begin_group(Tag(453), &[Tag(448), Tag(802)]);
        let party = parties.begin_instance();
        party.write_str(Tag(448), "FIRM-A");
        let mut sub_ids = party.begin_group(Tag(802), &[Tag(523)]);
        sub_ids.begin_instance().write_str(Tag(523), "DESK-1");
        sub_ids.finish();
        parties.begin_instance().write_str(Tag(448), "FIRM-B");
        parties.finish();

        let message = builder.finish().unwrap();

        assert_eq!(
            message.to_string(),
            "453=2|448=FIRM-A|802=1|523=DESK-1|448=FIRM-B"
        );
    }

    #[test]
    fn puts_the_fields_of_each_instance_in_the_order_of_the_group() {
        let mut builder = MessageBuilder::new();
        let mut parties = builder.begin_group(Tag(453), &[Tag(448), Tag(447), Tag(452)]);
        let party = parties.begin_instance();
        party.write_int(Tag(452), 1);
        party.write_str(Tag(448), "FIRM-A");
        let party = parties.begin_instance();
        party.write_str(Tag(448), "FIRM-B");
        party.write_int(Tag(452), 3);
        party.write_str(Tag(447), "D");
        parties.finish();
        builder.write_str(Tag(58), "after");

        let message = builder.finish().unwrap();

        assert_eq!(
            message.to_string(),
            "453=2|448=FIRM-A|452=1|448=FIRM-B|447=D|452=3|58=after"
        );
        assert_eq!(message.get_str(Tag(58)), Ok(Some("after")));
    }

    #[test]
    fn refuses_an_instance_that_does_not_start_with_the_delimiter() {
        let mut builder = MessageBuilder::new();
        let mut parties = builder.begin_group(Tag(453), &[Tag(448), Tag(452)]);
        parties.begin_instance().write_str(Tag(448), "FIRM-A");
        parties.begin_instance().write_int(Tag(452), 3);
        parties.finish();

        let refused = builder.finish().err();

        assert_eq!(
            refused,
            Some(WriteError::MissingDelimiter { tag: Tag(448) })
        );
    }

    #[test]
    fn refuses_an_instance_that_holds_the_delimiter_twice() {
        let mut builder = MessageBuilder::new();
        let mut parties = builder.begin_group(Tag(453), &[Tag(448), Tag(452)]);
        let party = parties.begin_instance();
        party.write_str(Tag(448), "FIRM-A");
        party.write_int(Tag(452), 1);
        party.write_str(Tag(448), "FIRM-B");
        parties.finish();

        let refused = builder.finish().err();

        assert_eq!(
            refused,
            Some(WriteError::RepeatedDelimiter { tag: Tag(448) })
        );
    }

    #[test]
    fn keeps_a_group_inside_an_instance_behind_its_count() {
        let mut builder = MessageBuilder::new();
        let mut parties = builder.begin_group(Tag(453), &[Tag(448), Tag(452), Tag(802)]);
        let party = parties.begin_instance();
        let mut sub_ids = party.begin_group(Tag(802), &[Tag(523), Tag(803)]);
        let sub_id = sub_ids.begin_instance();
        sub_id.write_int(Tag(803), 4);
        sub_id.write_str(Tag(523), "DESK-1");
        sub_ids.begin_instance().write_str(Tag(523), "DESK-2");
        sub_ids.finish();
        party.write_int(Tag(452), 1);
        party.write_str(Tag(448), "FIRM-A");
        parties.finish();

        let message = builder.finish().unwrap();

        assert_eq!(
            message.to_string(),
            "453=1|448=FIRM-A|452=1|802=2|523=DESK-1|803=4|523=DESK-2"
        );
    }
}
