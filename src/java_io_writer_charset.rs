// Complete profile factory fragment. Installed with the JavaCharset bundle.
#[derive(Debug)]
struct JavaProfileWriterEncoder {
    encoder: java_charset_runtime::ReplacementEncoder,
    max: f32,
}
impl JavaWriterEncoder for JavaProfileWriterEncoder {
    fn encode_into(&mut self, input: &[u16], output: &mut [u8], end: bool) -> JavaUtf8EncodeStep {
        let step = self.encoder.encode_into(input, output, end);
        JavaUtf8EncodeStep {
            consumed: step.consumed,
            produced: step.produced,
            status: match step.status {
                java_charset_runtime::EncodeStatus::Underflow => JavaUtf8EncodeStatus::Underflow,
                java_charset_runtime::EncodeStatus::Overflow => JavaUtf8EncodeStatus::Overflow,
            },
        }
    }
    fn finish_into(&mut self, output: &mut [u8]) -> JavaUtf8EncodeStep {
        let step = self.encoder.finish_into(output);
        JavaUtf8EncodeStep {
            consumed: step.consumed,
            produced: step.produced,
            status: match step.status {
                java_charset_runtime::EncodeStatus::Underflow => JavaUtf8EncodeStatus::Underflow,
                java_charset_runtime::EncodeStatus::Overflow => JavaUtf8EncodeStatus::Overflow,
            },
        }
    }
    fn max_bytes_per_char(&self) -> f32 {
        self.max
    }
}
// Only an actual resolved native profile may use this infallible streaming
// kernel. A future SOURCE resolved reference needs its own checked coder/domain
// contract; implementing String conversion alone cannot grant this writer ABI.
impl<C: JavaStringCharsetInput<Resolved = java_charset_runtime::Charset>> JavaWriterCharsetInput for C {
    fn java_writer_encoder(self) -> Result<Box<dyn JavaWriterEncoder>, JavaException> {
        let profile = self.java_string_charset_resolve()?;
        let encoder =
            java_charset_runtime::ReplacementEncoder::new(profile).map_err(
                |error| match error {
                    java_charset_runtime::CodecError::NoEncoder(_) => {
                        JavaException::from_constructor("UnsupportedOperationException", None, None)
                    }
                    java_charset_runtime::CodecError::ProfileUnavailable(name) => {
                        panic!("registered charset writer profile is unavailable: {name}")
                    }
                },
            )?;
        let max = profile
            .encoder_max_bytes_per_char()
            .expect("validated native encoder metadata");
        Ok(Box::new(JavaProfileWriterEncoder { encoder, max }))
    }
}
