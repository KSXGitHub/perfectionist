// Not flagged: reachable from the crate's public API, so callers
// outside the crate could pass anything.
pub fn exported(value: u32, verbose: bool) -> u32 {
    if verbose { value + 1 } else { value }
}

// Bad: every call passes a literal, and one of the three is in the
// `#[cfg(test)]` module, which still counts as a call site.
fn private(value: u32, verbose: bool) -> u32 {
    if verbose { value + 1 } else { value }
}

pub fn calls() -> u32 {
    exported(1, true) + private(1, true) + private(2, false)
}

mod inner {
    pub struct Thing;

    impl Thing {
        // Not flagged: method resolution needs the type reachable
        // rather than nameable, so another crate calls this as soon as
        // a public signature hands the type out.
        pub fn probe(&self, verbose: bool) -> u32 {
            if verbose { 1 } else { 0 }
        }
    }
}

#[expect(private_interfaces, reason = "handing the type out is the case")]
pub fn make() -> inner::Thing {
    inner::Thing
}

pub fn probes() -> u32 {
    make().probe(true) + make().probe(true)
}

#[cfg(test)]
mod tests {
    // Bad, where `exempt_tests` is `false`: the helper is defined in
    // test code.
    fn cfg_test_helper(value: u32, verbose: bool) -> u32 {
        if verbose { value + 1 } else { value }
    }

    #[test]
    fn test_function() {
        assert_eq!(cfg_test_helper(1, true), 2);
        assert_eq!(super::private(1, false), 1);
    }
}
