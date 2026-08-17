pub(crate) mod ship;
pub(crate) mod test;
pub(crate) mod up;

#[derive(Clone, Copy)]
pub(crate) struct Verb(&'static str);

impl Verb {
    pub(crate) const SHIP: Self = Self("ship");
    pub(crate) const TEST: Self = Self("test");
    pub(crate) const UP: Self = Self("up");

    pub(crate) const fn as_str(self) -> &'static str {
        self.0
    }
}
