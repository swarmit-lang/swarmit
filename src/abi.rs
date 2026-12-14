//! Definitions of the SwarmIt WebAssembly ABI, host import names,
//! linear memory layout, and trap conventions shared by codegen and runtime.

/// Host module name imported by compiled SwarmIt WebAssembly binaries.
pub const RUNTIME_MODULE: &str = "swarmit_rt";

/// Host import function names inside [`RUNTIME_MODULE`].
pub const FN_TRAP: &str = "trap";
pub const FN_IO_PRINT: &str = "io_print";
pub const FN_IO_PRINTLN: &str = "io_println";
pub const FN_CLOCK_NOW_MS: &str = "clock_now_ms";
pub const FN_RAND_I64: &str = "rand_i64";

/// Exported linear memory name.
pub const EXPORT_MEMORY: &str = "memory";

/// Prefix used for exported inline test functions.
pub const TEST_EXPORT_PREFIX: &str = "__swarmit_test_";

/// Reserved trap ID for WebAssembly out-of-memory conditions.
pub const OOM_TRAP_ID: i32 = 0;

/// Linear memory configuration.
pub const DATA_BASE: u32 = 16;
pub const INITIAL_MEMORY_PAGES: u64 = 16;
pub const MAX_MEMORY_PAGES: u64 = 256;
pub const WASM_PAGE_SIZE: i32 = 65_536;

/// Value & heap memory layout constants.
pub const STR_LEN_SIZE: usize = 4;
pub const STR_ALIGNMENT: usize = 4;
pub const HEAP_ALIGNMENT: usize = 8;
pub const STRUCT_FIELD_STRIDE: usize = 8;

/// Global index of the bump-allocator heap pointer in WASM.
pub const HEAP_PTR_GLOBAL: u32 = 0;

/// Returns the exported WASM symbol name for the `index`-th inline test.
pub fn test_export_name(index: usize) -> String {
    format!("{TEST_EXPORT_PREFIX}{index}")
}

/// Computes the byte offset of the `field_index`-th field within a struct record.
pub const fn struct_field_offset(field_index: usize) -> usize {
    field_index * STRUCT_FIELD_STRIDE
}

/// Computes the allocated byte size of a struct record with `field_count` fields.
pub const fn struct_byte_size(field_count: usize) -> i32 {
    let slots = if field_count == 0 { 1 } else { field_count };
    (slots * STRUCT_FIELD_STRIDE) as i32
}

/// Aligns `value` upward to the next multiple of `alignment` (which must be a power of two).
pub const fn align_up(value: usize, alignment: usize) -> usize {
    debug_assert!(alignment.is_power_of_two());
    (value + alignment - 1) & !(alignment - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alignment_and_struct_layout() {
        assert_eq!(align_up(0, 8), 0);
        assert_eq!(align_up(1, 8), 8);
        assert_eq!(align_up(8, 8), 8);
        assert_eq!(align_up(9, 8), 16);
        assert_eq!(struct_byte_size(0), 8);
        assert_eq!(struct_byte_size(3), 24);
        assert_eq!(struct_field_offset(0), 0);
        assert_eq!(struct_field_offset(2), 16);
        assert_eq!(test_export_name(4), "__swarmit_test_4");
    }
}
