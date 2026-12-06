use refix_driver_threaded::Driver;
use refix_session::{Event, SessionConfig};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = SessionConfig::new("FIX.4.4", "BUY", "VENUE")?;
    let mut driver = Driver::initiator("127.0.0.1:9876", config);

    loop {
        match driver.next_event() {
            Event::LoggedOn => println!("logged on"),
        }
    }
}
