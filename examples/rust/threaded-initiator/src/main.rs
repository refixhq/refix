use refix_driver_threaded::Driver;
use refix_fix44::{ExecutionReport, Message};
use refix_message::{Decimal, FieldWriter, RawMessage, Tag, TimePrecision, UtcTimestamp};
use refix_session::{Event, RejectReason, SessionConfig};
use std::time::{SystemTime, UNIX_EPOCH};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = SessionConfig::new("FIX.4.4", "BUY", "VENUE")?.with_heartbeat_seconds(0);
    let mut driver = Driver::initiator("127.0.0.1:9876", config);

    loop {
        match driver.next_event() {
            Event::LoggedOn => driver.send("D", &new_order_single())?,
            Event::Message(message) => match Message::from_raw(message) {
                Message::ExecutionReport(report) => {
                    if let Err(reason) = print_execution(&report) {
                        println!("rejected: {reason:?}");
                        driver.reject(report.raw(), reason)?;
                    }
                }
                other => println!("ignored: {other}"),
            },
        }
    }
}

/// A NewOrderSingle (35=D) to buy 100 EUR/USD at the market.
fn new_order_single() -> RawMessage {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the system clock is set after 1970");
    let transact_time = UtcTimestamp::new(now.as_nanos() as i64, TimePrecision::MILLIS);

    let mut body = FieldWriter::new();
    body.write_str(Tag(11), "ORDER-1").expect("a valid ClOrdID");
    body.write_str(Tag(55), "EUR/USD").expect("a valid Symbol");
    body.write_str(Tag(54), "1").expect("a valid Side");
    body.write_utc_timestamp(Tag(60), transact_time);
    body.write_decimal(Tag(38), Decimal::new(100, 0));
    body.write_str(Tag(40), "1").expect("a valid OrdType");
    body.finish()
}

/// Prints what an ExecutionReport (35=8) says about the order and who took part.
///
/// Fails with the reason to reject the report when a field cannot be read.
fn print_execution(report: &ExecutionReport) -> Result<(), RejectReason> {
    let cl_ord_id = report.cl_ord_id()?.ok_or(missing(11))?;
    let status = report.ord_status()?.ok_or(missing(39))?;
    let filled = report.cum_qty()?.ok_or(missing(14))?;
    let price = report.avg_px()?.ok_or(missing(6))?;
    println!("{cl_ord_id}: {status:?}, {filled} filled at {price}");

    for party in &report.party_ids()? {
        let id = party.party_id()?.ok_or(missing(448))?;
        let role = party.party_role()?.ok_or(missing(452))?;
        println!("  {role:?}: {id}");
    }

    Ok(())
}

/// The reason to reject a message that has no field `tag`.
fn missing(tag: u32) -> RejectReason {
    RejectReason::RequiredTagMissing(Tag(tag))
}
