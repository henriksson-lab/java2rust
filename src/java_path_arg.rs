pub trait JavaPathArg {
    fn into_path_value(self) -> String;
    fn into_path_value_result(self) -> Result<String, JavaException> where Self: Sized {
        Ok(self.into_path_value())
    }
    fn into_file_path_value_result(self) -> Result<String,JavaException> where Self:Sized {
        self.into_path_value_result()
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
}
impl<T:JavaPathArg+Clone> JavaPathArg for &Option<T> {
    fn into_path_value(self)->String {(*self).clone().into_path_value()}
    fn into_path_value_result(self)->Result<String,JavaException> {(*self).clone().into_path_value_result()}
    fn into_file_path_value_result(self)->Result<String,JavaException> {(*self).clone().into_file_path_value_result()}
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
    fn into_path_value(self) -> String {
        self.value
    }
}

impl JavaPathArg for &Path {
    fn into_path_value(self) -> String {
        self.value.clone()
    }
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
    fn into_path_value(self) -> String {
        self.value
    }
}

impl JavaPathArg for &File {
    fn into_path_value(self) -> String {
        self.value.clone()
    }
}
