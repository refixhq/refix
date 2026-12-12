use bytes::Bytes;
use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use refix_message::stream::Outcome;
use refix_message::{
    Decimal, Dialect, FieldWriter, MessageStream, RawMessage, Tag, TimePrecision, Tokenizer,
    UtcTimestamp,
};
use refix_session::{Effect, Effects, MonotonicTime, Now, Session, SessionConfig};
use std::hint::black_box;

fn send(c: &mut Criterion) {
    let order = order();
    let sent = logged_on().send_raw("D", order.clone(), now()).unwrap();
    assert_eq!(transmits(sent), 1);

    c.bench_function("send", |b| {
        b.iter_batched_ref(
            || (logged_on(), Some(order.clone())),
            |(session, order)| {
                let order = order.take().expect("one order for each session");
                session.send_raw("D", black_box(order), now())
            },
            BatchSize::SmallInput,
        )
    });
}

fn receive(c: &mut Criterion) {
    let mut session = logged_on();
    let mut stream = MessageStream::new(Dialect::new());
    let fill = wire(FILL);
    let reported = session.handle_message(message(FILL), now());
    assert_eq!(reports(reported), 1);

    c.bench_function("receive", |b| {
        b.iter(|| {
            stream.feed(black_box(&fill));
            let Outcome::Message(message) = stream.next_message() else {
                panic!("the stream holds a whole message");
            };
            session.handle_message(message, now())
        })
    });
}

fn resend(c: &mut Criterion) {
    let mut session = logged_on();
    let order = order();
    for _ in 0..100 {
        let _ = session.send_raw("D", order.clone(), now()).unwrap();
    }
    let request = message(RESEND_REQUEST);
    let sent = session.handle_message(request.clone(), now());
    // The logon is skipped with a gap fill.
    assert_eq!(transmits(sent), 101);

    c.bench_function("resend_100", |b| {
        b.iter_batched(
            || request.clone(),
            |request| session.handle_message(request, now()),
            BatchSize::SmallInput,
        )
    });
}

// The messages QuickFIX/J sends to the threaded initiator example.
const LOGON: &str = "8=FIX.4.4|9=62|35=A|34=1|49=VENUE|52=20261206-21:06:30.335|56=BUY|98=0|\
    108=0|10=056|";

const FILL: &str = "8=FIX.4.4|9=226|35=8|34=2|49=VENUE|52=20261206-21:06:30.376|56=BUY|6=1.0842|\
    11=ORDER-1|14=100|17=EXEC-1|31=1.0842|32=100|37=VENUE-1|39=2|54=1|55=EUR/USD|\
    60=20261206-21:06:30.375|150=F|151=0|453=2|448=VENUE|447=D|452=1|448=DESK-7|447=D|452=17|\
    10=059|";

const RESEND_REQUEST: &str = "8=FIX.4.4|9=60|35=2|34=3|49=VENUE|52=20261206-21:06:30.877|\
    56=BUY|7=1|16=0|10=201|";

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

criterion_group!(benches, send, receive, resend);
criterion_main!(benches);
