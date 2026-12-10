mod probe {
    use std::{
        sync::{Arc, Mutex, mpsc},
        thread,
        time::{Duration, Instant},
    };
    use translated::{CircularByteBuffer, JavaException, JavaMonitorThread};

    type Buffer = Arc<Mutex<CircularByteBuffer>>;
    type Bytes = Arc<Mutex<Vec<i8>>>;

    fn data(values: impl Into<Vec<i8>>) -> Bytes {
        Arc::new(Mutex::new(values.into()))
    }

    fn create(capacity: i32) -> Result<Buffer, JavaException> {
        Ok(Arc::new(Mutex::new(CircularByteBuffer::new(capacity)?)))
    }

    fn write(
        buffer: &Buffer,
        values: &Bytes,
        start: i32,
        count: i32,
    ) -> Result<i32, JavaException> {
        CircularByteBuffer::write_with_outer(buffer.clone(), Some(values.clone()), start, count)
    }

    fn read(buffer: &Buffer, values: &Bytes, start: i32, count: i32) -> Result<i32, JavaException> {
        CircularByteBuffer::read_with_outer(buffer.clone(), Some(values.clone()), start, count)
    }

    fn count(buffer: &Buffer) -> i32 {
        CircularByteBuffer::get_bytes_available_to_read_with_outer(buffer.clone())
    }

    fn closed(buffer: &Buffer) -> bool {
        CircularByteBuffer::is_closed_with_outer(buffer.clone())
    }

    fn text(error: &JavaException) -> String {
        String::from_utf16_lossy(error.get_message().unwrap().units())
    }

    fn await_waiter(owner: &JavaMonitorThread) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !owner.is_waiting() {
            assert!(
                Instant::now() < deadline,
                "worker did not join the Java monitor wait set"
            );
            thread::yield_now();
        }
    }

    pub fn run() -> Result<(), JavaException> {
        let buffer = create(5)?;
        let destination = data([0; 8]);
        println!(
            "initial={}|{}|{}",
            CircularByteBuffer::get_capacity_with_outer(buffer.clone()),
            count(&buffer),
            closed(&buffer)
        );
        println!("write={}", write(&buffer, &data([10, 11, 12, 13]), 0, 4)?);
        println!("read={}", read(&buffer, &destination, 1, 3)?);
        let input = data([14, 15, 16]);
        println!(
            "wrapWrite={}|{}",
            write(&buffer, &input, 0, 3)?,
            write(&buffer, &input, 1, 2)?
        );
        CircularByteBuffer::close_with_outer(buffer.clone());
        println!(
            "drain={}|{}|{}|{}|{}|{:?}",
            closed(&buffer),
            count(&buffer),
            read(&buffer, &destination, 4, 4)?,
            read(&buffer, &destination, 6, 2)?,
            read(&buffer, &destination, 0, 1)?,
            &*destination.lock().unwrap()
        );
        let error = write(&buffer, &input, 0, 1).unwrap_err();
        assert!(error.is_instance(&["IllegalStateException"]));
        println!("closedWrite={}", text(&error));

        let exchange = create(1)?;
        assert_eq!(write(&exchange, &data([41]), 0, 1)?, 1);
        let (sender, receiver) = mpsc::sync_channel(0);
        let writer_exchange = exchange.clone();
        let writer = thread::spawn(move || {
            sender.send(JavaMonitorThread::current()).unwrap();
            assert_eq!(write(&writer_exchange, &data([42]), 0, 1).unwrap(), 1);
        });
        let owner = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        await_waiter(&owner);
        assert_eq!(read(&exchange, &destination, 0, 1)?, 1);
        writer.join().unwrap();
        assert_eq!(read(&exchange, &destination, 1, 1)?, 1);
        let slots = destination.lock().unwrap();
        println!("exchange={}|{}|{}", slots[0], slots[1], count(&exchange));
        drop(slots);

        let (sender, receiver) = mpsc::sync_channel(0);
        let reader_exchange = exchange.clone();
        let reader = thread::spawn(move || {
            let owner = JavaMonitorThread::current();
            sender.send(owner.clone()).unwrap();
            let failure = read(&reader_exchange, &data([0]), 0, 1).unwrap_err();
            assert!(!owner.is_interrupted());
            failure
                .get_cause()
                .unwrap()
                .get_class()
                .get_name()
                .to_owned()
                + "|"
                + &text(&failure)
        });
        let owner = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        await_waiter(&owner);
        owner.interrupt();
        let result = reader.join().unwrap();
        let (cause, message) = result.split_once('|').unwrap();
        assert_eq!(count(&exchange), 0);
        println!("interruption={message}|{cause}");

        let checked = create(2)?;
        let null = CircularByteBuffer::write_with_outer(checked.clone(), None, 0, 1).unwrap_err();
        assert!(null.is_instance(&["NullPointerException"]));
        let bounds = write(&checked, &data([1]), -1, 1).unwrap_err();
        assert!(bounds.is_instance(&["ArrayIndexOutOfBoundsException"]));
        assert_eq!(count(&checked), 0);

        let alias_exchange = create(1)?;
        assert_eq!(write(&alias_exchange, &data([7]), 0, 1)?, 1);
        let aliased = data([8]);
        let (sender, receiver) = mpsc::sync_channel(0);
        let peer_buffer = alias_exchange.clone();
        let peer_array = aliased.clone();
        let writer = thread::spawn(move || {
            sender.send(JavaMonitorThread::current()).unwrap();
            assert_eq!(write(&peer_buffer, &peer_array, 0, 1).unwrap(), 1);
        });
        let owner = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        await_waiter(&owner);
        aliased.lock().unwrap()[0] = 9;
        assert_eq!(read(&alias_exchange, &destination, 0, 1)?, 1);
        writer.join().unwrap();
        assert_eq!(read(&alias_exchange, &destination, 0, 1)?, 1);
        assert_eq!(destination.lock().unwrap()[0], 9);
        Ok(())
    }
}

fn main() {
    probe::run().unwrap();
}
