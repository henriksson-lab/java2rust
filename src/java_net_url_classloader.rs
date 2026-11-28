// An unadmitted resource capability, not an alternate URL representation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct ClassLoader;
impl ClassLoader {
    pub fn get_system_resource<S: Into<String>>(_path: S) -> JavaNetURL {
        panic!("unsupported native resource lookup: native classpath resource catalogue required")
    }
    pub fn get_resource<S: Into<String>>(&self, _path: S) -> Option<JavaNetURL> {
        panic!("unsupported native resource lookup: native classpath resource catalogue required")
    }
    pub fn get_system_resource_as_stream<S: Into<String>>(_path: S) -> InputStream {
        panic!("unsupported native resource stream: native classpath resource catalogue required")
    }
    pub fn get_resource_as_stream<S: Into<String>>(&self, _path: S) -> Option<InputStream> {
        panic!("unsupported native resource stream: native classpath resource catalogue required")
    }
}
