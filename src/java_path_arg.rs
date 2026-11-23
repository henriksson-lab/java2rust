pub trait JavaPathArg {
    fn into_path_value(self) -> String;
    fn into_path_value_result(self) -> Result<String, JavaException> where Self: Sized {
        Ok(self.into_path_value())
    }
    fn into_file_path_value_result(self) -> Result<String,JavaException> where Self:Sized {
        self.into_path_value_result()
    }
    /// File constructors store Java text before native-path validation.
    fn into_java_file_string_result(self)->Result<__JAVA_FILE_STRING__,JavaException> where Self:Sized {
        self.into_path_value_result().map(|text| java_file_string(text.encode_utf16().collect()))
    }
    fn into_java_file_parent_result(self)->Result<Option<__JAVA_FILE_STRING__>,JavaException> where Self:Sized {
        self.into_java_file_string_result().map(Some)
    }
}

impl<T:JavaPathArg> JavaPathArg for Option<T> {
    fn into_path_value(self)->String {self.map(JavaPathArg::into_path_value).unwrap_or_default()}
    fn into_path_value_result(self)->Result<String,JavaException> {
        self.ok_or_else(||JavaException::from_constructor("NullPointerException",None,None))?.into_path_value_result()
    }
    fn into_file_path_value_result(self)->Result<String,JavaException> {
        self.ok_or_else(||JavaException::from_constructor("NullPointerException",None,None))?.into_file_path_value_result()
    }
    fn into_java_file_string_result(self)->Result<__JAVA_FILE_STRING__,JavaException> {
        self.ok_or_else(||JavaException::from_constructor("NullPointerException",None,None))?.into_java_file_string_result()
    }
    fn into_java_file_parent_result(self)->Result<Option<__JAVA_FILE_STRING__>,JavaException> {
        self.map(JavaPathArg::into_java_file_string_result).transpose()
    }
}
impl<T:JavaPathArg+Clone> JavaPathArg for &Option<T> {
    fn into_path_value(self)->String {(*self).clone().into_path_value()}
    fn into_path_value_result(self)->Result<String,JavaException> {(*self).clone().into_path_value_result()}
    fn into_file_path_value_result(self)->Result<String,JavaException> {(*self).clone().into_file_path_value_result()}
    fn into_java_file_string_result(self)->Result<__JAVA_FILE_STRING__,JavaException> {(*self).clone().into_java_file_string_result()}
    fn into_java_file_parent_result(self)->Result<Option<__JAVA_FILE_STRING__>,JavaException> {(*self).clone().into_java_file_parent_result()}
}
impl JavaPathArg for String {
    fn into_path_value(self) -> String {
        self
    }
}

impl JavaPathArg for &String {
    fn into_path_value(self) -> String {
        self.clone()
    }
}

impl JavaPathArg for &str {
    fn into_path_value(self) -> String {
        self.to_string()
    }
}



impl JavaPathArg for Path {
    fn into_path_value(self) -> String { self.native_text().to_owned() }
    fn into_java_file_string_result(self) -> Result<__JAVA_FILE_STRING__,JavaException> { Ok(self.to_string()) }
}

impl JavaPathArg for &Path {
    fn into_path_value(self) -> String { self.native_text().to_owned() }
    fn into_java_file_string_result(self) -> Result<__JAVA_FILE_STRING__,JavaException> { Ok(self.to_string()) }
}



impl JavaPathArg for URI {
    fn into_path_value(self) -> String {
        self.value
    }
}

impl JavaPathArg for &URI {
    fn into_path_value(self) -> String {
        self.value.clone()
    }
}

impl JavaPathArg for File {
    fn into_path_value(self) -> String {java_file_native_encoding(&java_file_units(&self.get_path()))}
    fn into_file_path_value_result(self)->Result<String,JavaException> {self.java_file_path_value_result()}
    fn into_java_file_string_result(self)->Result<__JAVA_FILE_STRING__,JavaException> {Ok(self.get_path())}
}
impl JavaPathArg for &File {
    fn into_path_value(self) -> String {java_file_native_encoding(&java_file_units(&self.get_path()))}
    fn into_file_path_value_result(self)->Result<String,JavaException> {self.java_file_path_value_result()}
    fn into_java_file_string_result(self)->Result<__JAVA_FILE_STRING__,JavaException> {Ok(self.get_path())}
}
