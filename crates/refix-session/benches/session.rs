use bytes::Bytes;
use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use refix_message::{
    Decimal, FieldWriter, RawMessage, Tag, TimePrecision, Tokenizer, UtcTimestamp,
};
use refix_session::{Effect, Effects, MonotonicTime, Now, Session, SessionConfig};
use std::hint::black_box;

fn send(c: &mut Criterion) {
    let order = order();
    let sent = logged_on().send("D", &order, now()).unwrap();
    assert_eq!(transmits(sent), 1);

    c.bench_function("send", |b| {
        b.iter_batched_ref(
            logged_on,
            |session| session.send("D", black_box(&order), now()),
            BatchSize::SmallInput,
        )
    });
}

// The logon QuickFIX/J sends to the threaded initiator example.
const LOGON: &str = "8=FIX.4.4|9=62|35=A|34=1|49=VENUE|52=20261206-21:06:30.335|56=BUY|98=0|\
    108=0|10=056|";

fn wire(text: &str) -> Bytes {
    Bytes::from(text.replace('|', "\x01"))
}

fn message(text: &str) -> RawMessage {
    Tokenizer::default().tokenize(wire(text)).unwrap()
}

fn now() -> Now {
    Now {
        monotonic: MonotonicTime::from_nanos(0),
        utc: UtcTimestamp::new(1_796_591_190_359_000_000, TimePrecision::MILLIS),
    }
}

/// A session that has connected and logged on.
fn logged_on() -> Session {
    let config = SessionConfig::new("FIX.4.4", "BUY", "VENUE").unwrap();
    let mut session = Session::initiator(config, now());
    let _ = session.handle_deadline(now());
    let _ = session.handle_connected(now());
    let _ = session.handle_deadline(now());
    let reported = session.handle_message(message(LOGON), now());
    assert_eq!(reports(reported), 1);

    session
}

/// The body of the NewOrderSingle (35=D) the example sends.
fn order() -> RawMessage {
    let mut body = FieldWriter::new();
    body.write_str(Tag(11), "ORDER-1").unwrap();
    body.write_str(Tag(55), "EUR/USD").unwrap();
    body.write_str(Tag(54), "1").unwrap();
    body.write_utc_timestamp(Tag(60), now().utc);
    body.write_decimal(Tag(38), Decimal::new(100, 0));
    body.write_str(Tag(40), "1").unwrap();
    body.finish()
}

fn transmits(effects: Effects) -> usize {
    let transmit = |effect: &Effect| matches!(effect, Effect::Transmit(_));
    effects.into_iter().filter(transmit).count()
}

fn reports(effects: Effects) -> usize {
    let report = |effect: &Effect| matches!(effect, Effect::Report(_));
    effects.into_iter().filter(report).count()
}

criterion_group!(benches, send);
criterion_main!(benches);
