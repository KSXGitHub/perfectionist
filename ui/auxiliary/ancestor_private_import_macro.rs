// edition:2024
//
// A crate whose exported macro writes a private `use` through `$crate`
// into the module that invokes it, so a descendant of that module can
// name the import while the path the import writes means nothing
// outside the macro.

pub mod origin {
    pub struct Thing;
}

#[macro_export]
macro_rules! import_thing {
    () => {
        use $crate::origin::Thing;
    };
}
