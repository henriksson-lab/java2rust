mod probe {
    use std::sync::{Arc, Mutex};
    use translated::{
        JavaException, JavaOutputByteArray, JavaReferenceIdentity, LocationAware, OutputStream,
        PositionalOutputDelegate, PositionalOutputStream,
    };

    fn bytes<const N: usize>(values: [i8; N]) -> Option<JavaOutputByteArray> {
        Some(Arc::new(Mutex::new(Vec::from(values))))
    }

    pub fn run() -> Result<(), JavaException> {
        let delegate = Arc::new(Mutex::new(PositionalOutputDelegate::new()));
        let delegate_view = OutputStream::from(delegate.clone());
        let owner = Arc::new(Mutex::new(PositionalOutputStream::new(Some(delegate_view))));
        let location = Box::<dyn LocationAware>::from(owner.clone());
        let output = OutputStream::from(owner);
        assert_eq!(
            output.java_reference_identity(),
            location.java_reference_identity()
        );
        println!("initial={}", location.get_position());
        output.write_int(0x1ff)?;
        println!("scalar={}", location.get_position());
        output.write_java_array(bytes([1, 2, 3]))?;
        println!("array={}", location.get_position());
        output.write_java_range(bytes([4, 5, 6]), 1, 2)?;
        println!("slice={}", location.get_position());
        output.write_java_array(bytes([]))?;
        println!("empty={}", location.get_position());
        delegate.lock().unwrap().fail_writes();
        let actual = output.write_java_array(bytes([7, 8])).unwrap_err();
        let expected = delegate.lock().unwrap().failure();
        println!(
            "failure={}|{}",
            actual.reference_identity() == expected.reference_identity(),
            location.get_position()
        );
        let error = output.write_java_array(None).unwrap_err();
        assert!(error.is_instance(&["NullPointerException"]));
        println!("nullArray={}", location.get_position());
        output.flush()?;
        output.close()?;
        let delegate = delegate.lock().unwrap();
        let snapshot = delegate.snapshot();
        let bytes = snapshot
            .lock()
            .unwrap()
            .iter()
            .map(|value| format!("{:02x}", *value as u8))
            .collect::<String>();
        println!(
            "delegate={bytes}|{}|{}",
            delegate.flushes(),
            delegate.closes()
        );
        Ok(())
    }
}

fn main() {
    probe::run().unwrap();
}
