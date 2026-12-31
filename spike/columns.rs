pub type Number<T> = fn(&T) -> Option<f64>;
pub type Text<T> = for<'a> fn(&'a T) -> &'a str;

pub enum Getter<T> {
    Number(Number<T>),
    Text(Text<T>),
}

pub struct Column<T> {
    pub name: &'static str,
    pub optional: bool,
    pub getter: Getter<T>,
}

impl<T> Column<T> {
    pub const fn number(name: &'static str, get: Number<T>) -> Self {
        Self {
            name,
            optional: false,
            getter: Getter::Number(get),
        }
    }
    pub const fn text(name: &'static str, get: Text<T>) -> Self {
        Self {
            name,
            optional: false,
            getter: Getter::Text(get),
        }
    }
    pub fn kind(&self) -> &'static str {
        match self.getter {
            Getter::Number(_) => "number",
            Getter::Text(_) => "text",
        }
    }
}

pub trait Record: Sized + 'static {
    fn columns() -> &'static [Column<Self>];
}
