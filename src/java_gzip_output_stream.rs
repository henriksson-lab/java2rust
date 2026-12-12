mod java_gzip_runtime {
    use super::{java_output_array_length, java_register_sync_array_class, JavaException,
        JavaMonitor, JavaOutputByteArray, JavaOutputStreamDispatch, OutputStream};
    use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void};
    use std::ptr;
    use std::sync::{Arc, Mutex};
    use std::sync::atomic::{AtomicBool, Ordering};

    const Z_OK: c_int = 0;
    const Z_STREAM_END: c_int = 1;
    const Z_BUF_ERROR: c_int = -5;
    const Z_NO_FLUSH: c_int = 0;
    const Z_FINISH: c_int = 4;
    const Z_DEFLATED: c_int = 8;
    const HEADER: [i8; 10] = [31, -117, 8, 0, 0, 0, 0, 0, 0, -1];

    #[repr(C)]
    struct ZStream {
        next_in: *const u8,
        avail_in: c_uint,
        total_in: c_ulong,
        next_out: *mut u8,
        avail_out: c_uint,
        total_out: c_ulong,
        message: *const c_char,
        state: *mut c_void,
        allocate: Option<unsafe extern "C" fn(*mut c_void, c_uint, c_uint) -> *mut c_void>,
        free: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
        opaque: *mut c_void,
        data_type: c_int,
        adler: c_ulong,
        reserved: c_ulong,
    }

    #[link(name = "z")]
    unsafe extern "C" {
        fn zlibVersion() -> *const c_char;
        fn deflateInit2_(
            stream: *mut ZStream, level: c_int, method: c_int, window_bits: c_int,
            memory_level: c_int, strategy: c_int, version: *const c_char, size: c_int,
        ) -> c_int;
        fn deflate(stream: *mut ZStream, flush: c_int) -> c_int;
        fn deflateParams(stream: *mut ZStream, level: c_int, strategy: c_int) -> c_int;
        fn deflateEnd(stream: *mut ZStream) -> c_int;
    }

    struct NativeCodec(Box<ZStream>);

    // The box retains the address zlib records when initializing its stream.
    // We clear temporary input and output pointers after each call, and only
    // access the codec through the Java deflater's state mutex.
    unsafe impl Send for NativeCodec {}

    impl NativeCodec {
        fn new() -> Result<Self, JavaException> {
            // zlib requires a zeroed stream with its default allocator.
            let mut raw = Box::new(unsafe { std::mem::zeroed::<ZStream>() });
            let status = unsafe {
                deflateInit2_(&mut *raw, -1, Z_DEFLATED, -15, 8, 0, zlibVersion(),
                    std::mem::size_of::<ZStream>() as c_int)
            };
            match status {
                Z_OK => Ok(Self(raw)),
                -4 => Err(exception("OutOfMemoryError")),
                _ => Err(codec_error(status)),
            }
        }

        fn advance(&mut self, input: &[i8], output: &mut [i8], finishing: bool, level: Option<i32>)
            -> Result<Step, JavaException>
        {
            let raw = &mut *self.0;
            raw.next_in = input.as_ptr().cast();
            raw.avail_in = input.len() as c_uint;
            raw.next_out = output.as_mut_ptr().cast();
            raw.avail_out = output.len() as c_uint;
            // zlib borrows the slices only for this call and never invokes Java.
            let status = unsafe {
                if let Some(level) = level {
                    deflateParams(raw, level, 0)
                } else {
                    deflate(raw, if finishing { Z_FINISH } else { Z_NO_FLUSH })
                }
            };
            let consumed = input.len() - raw.avail_in as usize;
            let written = output.len() - raw.avail_out as usize;
            raw.next_in = ptr::null();
            raw.next_out = ptr::null_mut();
            if !matches!(status, Z_OK | Z_BUF_ERROR | Z_STREAM_END) {
                return Err(codec_error(status));
            }
            Ok(Step {
                consumed,
                written,
                finished: status == Z_STREAM_END,
                changed_level: level.is_some() && status == Z_OK,
            })
        }
    }

    impl Drop for NativeCodec {
        fn drop(&mut self) {
            unsafe { deflateEnd(&mut *self.0); }
        }
    }

    struct Step {
        consumed: usize,
        written: usize,
        finished: bool,
        changed_level: bool,
    }

    struct Input {
        bytes: JavaOutputByteArray,
        position: usize,
        end: usize,
    }

    struct DeflaterState {
        codec: Option<NativeCodec>,
        input: Option<Input>,
        bytes_read: u32,
        level: i32,
        pending_level: Option<i32>,
        finishing: bool,
        finished: bool,
    }

    #[derive(Clone)]
    pub(crate) struct JavaGzipDeflater(Arc<Mutex<DeflaterState>>);

    impl JavaGzipDeflater {
        fn new() -> Result<Self, JavaException> {
            Ok(Self(Arc::new(Mutex::new(DeflaterState {
                codec: Some(NativeCodec::new()?),
                input: None,
                bytes_read: 0,
                level: -1,
                pending_level: None,
                finishing: false,
                finished: false,
            }))))
        }

        pub(crate) fn set_level(&self, level: i32) -> Result<(), JavaException> {
            if !(-1..=9).contains(&level) {
                return Err(exception("IllegalArgumentException"));
            }
            let mut state = self.0.lock().unwrap();
            if state.level != level {
                state.level = level;
                state.pending_level = Some(level);
            }
            Ok(())
        }

        fn advance(&self, buffer: &JavaOutputByteArray) -> Result<Step, JavaException> {
            let mut state = self.0.lock().unwrap();
            let input = state.input.as_ref()
                .map(|input| (input.bytes.clone(), input.position..input.end));
            let finishing = state.finishing;
            let level = state.pending_level;
            let codec = state.codec.as_mut().ok_or_else(|| {
                JavaException::new("NullPointerException", "Deflater has been closed".to_string())
            })?;
            let step = if let Some((bytes, range)) = input {
                if Arc::ptr_eq(&bytes, buffer) {
                    let mut output = buffer.lock().unwrap();
                    let input = output[range].to_vec();
                    codec.advance(&input, &mut output, finishing, level)?
                } else {
                    let input = bytes.lock().unwrap();
                    let mut output = buffer.lock().unwrap();
                    codec.advance(&input[range], &mut output, finishing, level)?
                }
            } else {
                codec.advance(&[], &mut buffer.lock().unwrap(), finishing, level)?
            };
            if let Some(input) = state.input.as_mut() {
                input.position += step.consumed;
                if input.position == input.end {
                    state.input = None;
                }
            }
            state.bytes_read = state.bytes_read.wrapping_add(step.consumed as u32);
            state.finished |= step.finished;
            if step.changed_level {
                state.pending_level = None;
            }
            Ok(step)
        }

        fn end(&self) {
            let mut state = self.0.lock().unwrap();
            state.codec = None;
            state.input = None;
        }
    }

    struct GzipState {
        output: OutputStream,
        buffer: JavaOutputByteArray,
        deflater: JavaGzipDeflater,
        crc: Mutex<u32>,
        monitor: JavaMonitor,
        closed: AtomicBool,
    }

    #[derive(Clone)]
    pub struct JavaGzipOutputStream(Arc<GzipState>);

    impl JavaGzipOutputStream {
        pub fn new(output: Option<OutputStream>, size: i32) -> Result<Self, JavaException> {
            let output = output.ok_or_else(|| exception("NullPointerException"))?;
            let deflater = JavaGzipDeflater::new()?;
            if size <= 0 {
                return Err(JavaException::new("IllegalArgumentException", "buffer size <= 0"));
            }
            let mut bytes = Vec::new();
            bytes.try_reserve_exact(size as usize).map_err(|_| exception("OutOfMemoryError"))?;
            bytes.resize(size as usize, 0_i8);
            let member = Self(Arc::new(GzipState {
                output,
                buffer: array(bytes),
                deflater,
                crc: Mutex::new(!0),
                monitor: JavaMonitor::new(),
                closed: AtomicBool::new(false),
            }));
            member.0.output.write_java_array(Some(array(HEADER.to_vec())))?;
            Ok(member)
        }

        pub(crate) fn deflater(&self) -> JavaGzipDeflater { self.0.deflater.clone() }

        pub fn write_int(&self, value: i32) -> Result<(), JavaException> {
            self.write_java_range(Some(array(vec![value as i8])), 0, 1)
        }

        pub fn write_java_array(&self, bytes: Option<JavaOutputByteArray>) -> Result<(), JavaException> {
            let length = java_output_array_length(&bytes)?;
            self.write_java_range(bytes, 0, length)
        }

        pub fn write_java_range(&self, bytes: Option<JavaOutputByteArray>, offset: i32, length: i32)
            -> Result<(), JavaException>
        {
            let _monitor = self.0.monitor.enter();
            if self.0.deflater.0.lock().unwrap().finished {
                return Err(JavaException::new("IOException", "write beyond end of stream".to_string()));
            }
            let size = java_output_array_length(&bytes)?;
            let end = offset.checked_add(length).filter(|end| offset >= 0 && length >= 0 && *end <= size)
                .ok_or_else(|| exception("IndexOutOfBoundsException"))?;
            if length == 0 { return Ok(()); }

            let bytes = bytes.expect("checked byte array");
            let range = offset as usize..end as usize;
            self.0.deflater.0.lock().unwrap().input = Some(Input {
                bytes: bytes.clone(), position: range.start, end: range.end,
            });
            while self.0.deflater.0.lock().unwrap().input.is_some() {
                let step = self.0.deflater.advance(&self.0.buffer)?;
                self.send_range(step.written)?;
                if step.consumed == 0 && step.written == 0 && !step.changed_level {
                    return Err(codec_error(Z_BUF_ERROR));
                }
            }
            let mut crc = self.0.crc.lock().unwrap();
            for &byte in &bytes.lock().unwrap()[range] {
                *crc ^= u32::from(byte as u8);
                for _ in 0..8 {
                    let mask = 0_u32.wrapping_sub(*crc & 1);
                    *crc = (*crc >> 1) ^ (0xedb8_8320 & mask);
                }
            }
            Ok(())
        }

        pub fn flush(&self) -> Result<(), JavaException> { self.0.output.flush() }

        pub fn finish(&self) -> Result<(), JavaException> {
            {
                let mut state = self.0.deflater.0.lock().unwrap();
                if state.finished { return Ok(()); }
                state.finishing = true;
            }
            let result = self.finish_member();
            if result.as_ref().is_err_and(|error| error.is_instance(&["java.io.IOException"])) {
                self.0.deflater.end();
            }
            result
        }

        fn finish_member(&self) -> Result<(), JavaException> {
            while !self.0.deflater.0.lock().unwrap().finished {
                let step = self.0.deflater.advance(&self.0.buffer)?;
                if step.finished {
                    let trailer = self.trailer();
                    let mut buffer = self.0.buffer.lock().unwrap();
                    if buffer.len() - step.written >= 8 {
                        buffer[step.written..step.written + 8].copy_from_slice(&trailer);
                        drop(buffer);
                        return self.send_range(step.written + 8);
                    }
                }
                self.send_range(step.written)?;
                if step.consumed == 0 && step.written == 0 && !step.finished && !step.changed_level {
                    return Err(codec_error(Z_BUF_ERROR));
                }
            }
            self.0.output.write_java_array(Some(array(self.trailer().to_vec())))
        }

        fn trailer(&self) -> [i8; 8] {
            let crc = !*self.0.crc.lock().unwrap();
            let size = self.0.deflater.0.lock().unwrap().bytes_read;
            let mut trailer = [0; 8];
            for (slot, byte) in trailer.iter_mut().zip(crc.to_le_bytes().into_iter().chain(size.to_le_bytes())) {
                *slot = byte as i8;
            }
            trailer
        }

        fn send_range(&self, written: usize) -> Result<(), JavaException> {
            if written != 0 {
                self.0.output.write_java_range(Some(self.0.buffer.clone()), 0, written as i32)?;
            }
            Ok(())
        }

        pub fn close(&self) -> Result<(), JavaException> {
            if self.0.closed.load(Ordering::Acquire) { return Ok(()); }
            let result = self.finish();
            self.0.deflater.end();
            result?;
            self.0.output.close()?;
            self.0.closed.store(true, Ordering::Release);
            Ok(())
        }
    }

    impl JavaOutputStreamDispatch for JavaGzipOutputStream {
        fn identity(&self) -> *const () { Arc::as_ptr(&self.0).cast() }
        fn write_int(&self, value: i32) -> Result<(), JavaException> { self.write_int(value) }
        fn write_array(&self, bytes: Option<JavaOutputByteArray>) -> Result<(), JavaException> {
            self.write_java_array(bytes)
        }
        fn write_range(&self, bytes: Option<JavaOutputByteArray>, offset: i32, length: i32)
            -> Result<(), JavaException>
        {
            self.write_java_range(bytes, offset, length)
        }
        fn flush(&self) -> Result<(), JavaException> { self.flush() }
        fn close(&self) -> Result<(), JavaException> { self.close() }
    }

    fn array(bytes: Vec<i8>) -> JavaOutputByteArray {
        java_register_sync_array_class(Arc::new(Mutex::new(bytes)), "[B")
    }

    fn exception(class_name: &'static str) -> JavaException {
        JavaException::from_open_cause_constructor(class_name, None)
    }

    fn codec_error(status: c_int) -> JavaException {
        JavaException::new("InternalError", format!("zlib deflate failed ({status})"))
    }
}
pub use java_gzip_runtime::JavaGzipOutputStream;
pub type GZIPOutputStream = JavaGzipOutputStream;
pub type JavaUtilZipGZIPOutputStream = JavaGzipOutputStream;

impl From<GZIPOutputStream> for OutputStream {
    fn from(value: GZIPOutputStream) -> Self { Self::from_source(value) }
}
