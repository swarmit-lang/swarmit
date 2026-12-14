//! Low-level WebAssembly runtime helper functions synthesized into every compiled module.

use super::mem_arg;
use crate::abi;
use wasm_encoder::{BlockType, Function, Instruction, ValType};

/// `__swarmit_alloc(size: i32) -> i32`: 8-byte aligned bump allocator with `memory.grow`.
pub(super) fn emit_alloc_fn(fn_trap: u32) -> Function {
    // param 0: size (i32)
    // local 1: ptr, local 2: new_end, local 3: mem_bytes, local 4: pages_needed
    let mut f = Function::new([(4, ValType::I32)]);

    f.instruction(&Instruction::GlobalGet(abi::HEAP_PTR_GLOBAL));
    f.instruction(&Instruction::LocalSet(1));

    // new_end = ptr + ((size + 7) & ~7)
    let align_mask = (abi::HEAP_ALIGNMENT as i32) - 1;
    f.instruction(&Instruction::LocalGet(1));
    f.instruction(&Instruction::LocalGet(0));
    f.instruction(&Instruction::I32Const(align_mask));
    f.instruction(&Instruction::I32Add);
    f.instruction(&Instruction::I32Const(!align_mask));
    f.instruction(&Instruction::I32And);
    f.instruction(&Instruction::I32Add);
    f.instruction(&Instruction::LocalSet(2));

    // mem_bytes = memory.size * WASM_PAGE_SIZE
    f.instruction(&Instruction::MemorySize(0));
    f.instruction(&Instruction::I32Const(abi::WASM_PAGE_SIZE));
    f.instruction(&Instruction::I32Mul);
    f.instruction(&Instruction::LocalSet(3));

    // if new_end > mem_bytes -> grow
    f.instruction(&Instruction::LocalGet(2));
    f.instruction(&Instruction::LocalGet(3));
    f.instruction(&Instruction::I32GtU);
    f.instruction(&Instruction::If(BlockType::Empty));
    {
        f.instruction(&Instruction::LocalGet(2));
        f.instruction(&Instruction::LocalGet(3));
        f.instruction(&Instruction::I32Sub);
        f.instruction(&Instruction::I32Const(abi::WASM_PAGE_SIZE - 1));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::I32Const(abi::WASM_PAGE_SIZE));
        f.instruction(&Instruction::I32DivU);
        f.instruction(&Instruction::LocalSet(4));

        f.instruction(&Instruction::LocalGet(4));
        f.instruction(&Instruction::MemoryGrow(0));
        f.instruction(&Instruction::I32Const(-1));
        f.instruction(&Instruction::I32Eq);
        f.instruction(&Instruction::If(BlockType::Empty));
        f.instruction(&Instruction::I32Const(abi::OOM_TRAP_ID));
        f.instruction(&Instruction::Call(fn_trap));
        f.instruction(&Instruction::Unreachable);
        f.instruction(&Instruction::End);
    }
    f.instruction(&Instruction::End);

    f.instruction(&Instruction::LocalGet(2));
    f.instruction(&Instruction::GlobalSet(abi::HEAP_PTR_GLOBAL));
    f.instruction(&Instruction::LocalGet(1));
    f.instruction(&Instruction::End);
    f
}

/// `__swarmit_str_eq(a: i32, b: i32) -> i32`: byte-wise string equality.
pub(super) fn emit_str_eq_fn() -> Function {
    // param 0: a, param 1: b
    // local 2: len, local 3: i
    let hdr = abi::STR_LEN_SIZE as u64;
    let mut f = Function::new([(2, ValType::I32)]);

    f.instruction(&Instruction::LocalGet(0));
    f.instruction(&Instruction::I32Load(mem_arg(0, 2)));
    f.instruction(&Instruction::LocalTee(2));

    f.instruction(&Instruction::LocalGet(1));
    f.instruction(&Instruction::I32Load(mem_arg(0, 2)));
    f.instruction(&Instruction::I32Ne);
    f.instruction(&Instruction::If(BlockType::Empty));
    f.instruction(&Instruction::I32Const(0));
    f.instruction(&Instruction::Return);
    f.instruction(&Instruction::End);

    f.instruction(&Instruction::I32Const(0));
    f.instruction(&Instruction::LocalSet(3));

    f.instruction(&Instruction::Block(BlockType::Empty));
    f.instruction(&Instruction::Loop(BlockType::Empty));
    {
        f.instruction(&Instruction::LocalGet(3));
        f.instruction(&Instruction::LocalGet(2));
        f.instruction(&Instruction::I32GeU);
        f.instruction(&Instruction::BrIf(1));

        f.instruction(&Instruction::LocalGet(0));
        f.instruction(&Instruction::LocalGet(3));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::I32Load8U(mem_arg(hdr, 0)));

        f.instruction(&Instruction::LocalGet(1));
        f.instruction(&Instruction::LocalGet(3));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::I32Load8U(mem_arg(hdr, 0)));

        f.instruction(&Instruction::I32Ne);
        f.instruction(&Instruction::If(BlockType::Empty));
        f.instruction(&Instruction::I32Const(0));
        f.instruction(&Instruction::Return);
        f.instruction(&Instruction::End);

        f.instruction(&Instruction::LocalGet(3));
        f.instruction(&Instruction::I32Const(1));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::LocalSet(3));
        f.instruction(&Instruction::Br(0));
    }
    f.instruction(&Instruction::End);
    f.instruction(&Instruction::End);

    f.instruction(&Instruction::I32Const(1));
    f.instruction(&Instruction::End);
    f
}

/// `__swarmit_str_concat(a: i32, b: i32) -> i32`: allocates and concatenates two strings.
pub(super) fn emit_str_concat_fn(fn_alloc: u32) -> Function {
    // param 0: a, param 1: b
    // local 2: len_a, local 3: len_b, local 4: total, local 5: dst, local 6: i
    let hdr = abi::STR_LEN_SIZE as u64;
    let mut f = Function::new([(5, ValType::I32)]);

    f.instruction(&Instruction::LocalGet(0));
    f.instruction(&Instruction::I32Load(mem_arg(0, 2)));
    f.instruction(&Instruction::LocalSet(2));

    f.instruction(&Instruction::LocalGet(1));
    f.instruction(&Instruction::I32Load(mem_arg(0, 2)));
    f.instruction(&Instruction::LocalSet(3));

    f.instruction(&Instruction::LocalGet(2));
    f.instruction(&Instruction::LocalGet(3));
    f.instruction(&Instruction::I32Add);
    f.instruction(&Instruction::LocalSet(4));

    f.instruction(&Instruction::LocalGet(4));
    f.instruction(&Instruction::I32Const(abi::STR_LEN_SIZE as i32));
    f.instruction(&Instruction::I32Add);
    f.instruction(&Instruction::Call(fn_alloc));
    f.instruction(&Instruction::LocalSet(5));

    f.instruction(&Instruction::LocalGet(5));
    f.instruction(&Instruction::LocalGet(4));
    f.instruction(&Instruction::I32Store(mem_arg(0, 2)));

    // copy a
    f.instruction(&Instruction::I32Const(0));
    f.instruction(&Instruction::LocalSet(6));
    f.instruction(&Instruction::Block(BlockType::Empty));
    f.instruction(&Instruction::Loop(BlockType::Empty));
    {
        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::LocalGet(2));
        f.instruction(&Instruction::I32GeU);
        f.instruction(&Instruction::BrIf(1));

        f.instruction(&Instruction::LocalGet(5));
        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::I32Add);

        f.instruction(&Instruction::LocalGet(0));
        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::I32Load8U(mem_arg(hdr, 0)));

        f.instruction(&Instruction::I32Store8(mem_arg(hdr, 0)));

        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::I32Const(1));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::LocalSet(6));
        f.instruction(&Instruction::Br(0));
    }
    f.instruction(&Instruction::End);
    f.instruction(&Instruction::End);

    // copy b
    f.instruction(&Instruction::I32Const(0));
    f.instruction(&Instruction::LocalSet(6));
    f.instruction(&Instruction::Block(BlockType::Empty));
    f.instruction(&Instruction::Loop(BlockType::Empty));
    {
        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::LocalGet(3));
        f.instruction(&Instruction::I32GeU);
        f.instruction(&Instruction::BrIf(1));

        f.instruction(&Instruction::LocalGet(5));
        f.instruction(&Instruction::LocalGet(2));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::I32Add);

        f.instruction(&Instruction::LocalGet(1));
        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::I32Load8U(mem_arg(hdr, 0)));

        f.instruction(&Instruction::I32Store8(mem_arg(hdr, 0)));

        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::I32Const(1));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::LocalSet(6));
        f.instruction(&Instruction::Br(0));
    }
    f.instruction(&Instruction::End);
    f.instruction(&Instruction::End);

    f.instruction(&Instruction::LocalGet(5));
    f.instruction(&Instruction::End);
    f
}

/// `__swarmit_str_from_i64(n: i64) -> i32`: formats a signed 64-bit integer to decimal string.
pub(super) fn emit_str_from_i64_fn(fn_alloc: u32) -> Function {
    // param 0: n (i64)
    // local 1: u (i64), local 2: is_neg, local 3: buf, local 4: len, local 5: dst, local 6: i
    let hdr = abi::STR_LEN_SIZE as u64;
    let mut f = Function::new([(1, ValType::I64), (5, ValType::I32)]);

    f.instruction(&Instruction::I32Const(32));
    f.instruction(&Instruction::Call(fn_alloc));
    f.instruction(&Instruction::LocalSet(3));

    // if n < 0 { is_neg = 1; u = 0 - n } else { is_neg = 0; u = n }
    // Wrapping 0 - i64::MIN yields 2^63 in unsigned arithmetic, handled by div_u/rem_u.
    f.instruction(&Instruction::LocalGet(0));
    f.instruction(&Instruction::I64Const(0));
    f.instruction(&Instruction::I64LtS);
    f.instruction(&Instruction::If(BlockType::Empty));
    f.instruction(&Instruction::I32Const(1));
    f.instruction(&Instruction::LocalSet(2));
    f.instruction(&Instruction::I64Const(0));
    f.instruction(&Instruction::LocalGet(0));
    f.instruction(&Instruction::I64Sub);
    f.instruction(&Instruction::LocalSet(1));
    f.instruction(&Instruction::Else);
    f.instruction(&Instruction::I32Const(0));
    f.instruction(&Instruction::LocalSet(2));
    f.instruction(&Instruction::LocalGet(0));
    f.instruction(&Instruction::LocalSet(1));
    f.instruction(&Instruction::End);

    // Extract digits in reverse into buf[len]
    f.instruction(&Instruction::I32Const(0));
    f.instruction(&Instruction::LocalSet(4));
    f.instruction(&Instruction::Block(BlockType::Empty));
    f.instruction(&Instruction::Loop(BlockType::Empty));
    {
        f.instruction(&Instruction::LocalGet(3));
        f.instruction(&Instruction::LocalGet(4));
        f.instruction(&Instruction::I32Add);

        f.instruction(&Instruction::LocalGet(1));
        f.instruction(&Instruction::I64Const(10));
        f.instruction(&Instruction::I64RemU);
        f.instruction(&Instruction::I32WrapI64);
        f.instruction(&Instruction::I32Const(b'0' as i32));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::I32Store8(mem_arg(0, 0)));

        f.instruction(&Instruction::LocalGet(4));
        f.instruction(&Instruction::I32Const(1));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::LocalSet(4));

        f.instruction(&Instruction::LocalGet(1));
        f.instruction(&Instruction::I64Const(10));
        f.instruction(&Instruction::I64DivU);
        f.instruction(&Instruction::LocalTee(1));
        f.instruction(&Instruction::I64Const(0));
        f.instruction(&Instruction::I64Ne);
        f.instruction(&Instruction::BrIf(0));
    }
    f.instruction(&Instruction::End);
    f.instruction(&Instruction::End);

    // if is_neg: buf[len++] = '-'
    f.instruction(&Instruction::LocalGet(2));
    f.instruction(&Instruction::If(BlockType::Empty));
    f.instruction(&Instruction::LocalGet(3));
    f.instruction(&Instruction::LocalGet(4));
    f.instruction(&Instruction::I32Add);
    f.instruction(&Instruction::I32Const(b'-' as i32));
    f.instruction(&Instruction::I32Store8(mem_arg(0, 0)));
    f.instruction(&Instruction::LocalGet(4));
    f.instruction(&Instruction::I32Const(1));
    f.instruction(&Instruction::I32Add);
    f.instruction(&Instruction::LocalSet(4));
    f.instruction(&Instruction::End);

    // dst = alloc(STR_LEN_SIZE + len)
    f.instruction(&Instruction::LocalGet(4));
    f.instruction(&Instruction::I32Const(abi::STR_LEN_SIZE as i32));
    f.instruction(&Instruction::I32Add);
    f.instruction(&Instruction::Call(fn_alloc));
    f.instruction(&Instruction::LocalSet(5));

    f.instruction(&Instruction::LocalGet(5));
    f.instruction(&Instruction::LocalGet(4));
    f.instruction(&Instruction::I32Store(mem_arg(0, 2)));

    // Reverse buf into dst[STR_LEN_SIZE..STR_LEN_SIZE+len]
    f.instruction(&Instruction::I32Const(0));
    f.instruction(&Instruction::LocalSet(6));
    f.instruction(&Instruction::Block(BlockType::Empty));
    f.instruction(&Instruction::Loop(BlockType::Empty));
    {
        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::LocalGet(4));
        f.instruction(&Instruction::I32GeU);
        f.instruction(&Instruction::BrIf(1));

        f.instruction(&Instruction::LocalGet(5));
        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::I32Add);

        f.instruction(&Instruction::LocalGet(3));
        f.instruction(&Instruction::LocalGet(4));
        f.instruction(&Instruction::I32Const(1));
        f.instruction(&Instruction::I32Sub);
        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::I32Sub);
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::I32Load8U(mem_arg(0, 0)));

        f.instruction(&Instruction::I32Store8(mem_arg(hdr, 0)));

        f.instruction(&Instruction::LocalGet(6));
        f.instruction(&Instruction::I32Const(1));
        f.instruction(&Instruction::I32Add);
        f.instruction(&Instruction::LocalSet(6));
        f.instruction(&Instruction::Br(0));
    }
    f.instruction(&Instruction::End);
    f.instruction(&Instruction::End);

    f.instruction(&Instruction::LocalGet(5));
    f.instruction(&Instruction::End);
    f
}
