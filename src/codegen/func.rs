use super::{Codegen, TrapKind, mem_arg, wasm_val_type};
use crate::abi;
use crate::ast::*;
use crate::checker::{Builtin, ResolvedCall, Type};
use crate::span::Span;
use std::collections::HashMap;
use wasm_encoder::{BlockType, Function, Instruction, ValType};

struct LoopTargets {
    break_depth: u32,
    continue_depth: u32,
}

pub(super) struct FnCompiler<'a, 'b> {
    cg: &'b mut Codegen<'a>,
    owner: String,
    contracts: &'a [Contract],
    param_count: u32,
    extra_locals: Vec<ValType>,
    scopes: Vec<HashMap<String, u32>>,
    result_local: Option<u32>,
    in_ensures: bool,
    block_depth: u32,
    loops: Vec<LoopTargets>,
    insts: Vec<Instruction<'static>>,
}

impl<'a, 'b> FnCompiler<'a, 'b> {
    pub(super) fn compile_user_fn(
        cg: &'b mut Codegen<'a>,
        fn_idx: usize,
        f: &'a FnDef,
    ) -> Function {
        let sig = cg.checked.functions[fn_idx].clone();
        let mut fc = Self::new(cg, sig.name.clone(), &f.contracts);

        for (pname, _) in &sig.params {
            let idx = fc.param_count;
            fc.param_count += 1;
            fc.bind_var(pname.clone(), idx);
        }

        let has_ensures = f.contracts.iter().any(|c| c.kind == ContractKind::Ensures);
        if has_ensures && let Some(vt) = wasm_val_type(&sig.return_type) {
            fc.result_local = Some(fc.alloc_local(vt));
        }

        for c in f
            .contracts
            .iter()
            .filter(|c| c.kind == ContractKind::Requires)
        {
            let snippet = fc.cg.source.slice(c.expr.span).trim();
            fc.emit_trap_unless(
                &c.expr,
                TrapKind::Requires,
                format!("requires {snippet}"),
                c.span,
            );
        }

        fc.emit_block(&f.body);

        if sig.return_type == Type::Unit {
            fc.emit_ensures_checks();
        } else {
            // Checker guarantees all paths return a value.
            fc.emit(Instruction::Unreachable);
        }

        fc.finish()
    }

    pub(super) fn compile_test_fn(cg: &'b mut Codegen<'a>, t: &'a TestDef) -> Function {
        let mut fc = Self::new(cg, format!("test \"{}\"", t.name), &[]);
        fc.emit_block(&t.body);
        fc.finish()
    }

    fn new(cg: &'b mut Codegen<'a>, owner: String, contracts: &'a [Contract]) -> Self {
        Self {
            cg,
            owner,
            contracts,
            param_count: 0,
            extra_locals: Vec::new(),
            scopes: vec![HashMap::new()],
            result_local: None,
            in_ensures: false,
            block_depth: 0,
            loops: Vec::new(),
            insts: Vec::new(),
        }
    }

    fn alloc_local(&mut self, vt: ValType) -> u32 {
        let idx = self.param_count + self.extra_locals.len() as u32;
        self.extra_locals.push(vt);
        idx
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn bind_var(&mut self, name: String, local_idx: u32) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, local_idx);
        }
    }

    fn lookup_var(&self, name: &str) -> u32 {
        let scopes = if self.in_ensures {
            // Contracts are checked in the parameter scope, outside the function body.
            &self.scopes[..1]
        } else {
            &self.scopes
        };
        for scope in scopes.iter().rev() {
            if let Some(&idx) = scope.get(name) {
                return idx;
            }
        }
        panic!("internal compiler error: unresolved variable '{name}' in codegen");
    }

    fn expr_type(&self, expr: &Expr) -> &Type {
        self.cg
            .checked
            .expr_types
            .get(&expr.id)
            .unwrap_or(&Type::Unit)
    }

    fn emit(&mut self, inst: Instruction<'static>) {
        self.insts.push(inst);
    }

    fn emit_trap_unless(&mut self, cond: &Expr, kind: TrapKind, detail: String, span: Span) {
        let trap_id = self.cg.add_trap(kind, &self.owner, detail, span);
        self.emit_expr(cond);
        self.emit(Instruction::I32Eqz);
        self.emit(Instruction::If(BlockType::Empty));
        self.emit(Instruction::I32Const(trap_id));
        self.emit(Instruction::Call(self.cg.imports.trap));
        self.emit(Instruction::Unreachable);
        self.emit(Instruction::End);
    }

    fn emit_ensures_checks(&mut self) {
        self.in_ensures = true;
        for c in self
            .contracts
            .iter()
            .filter(|c| c.kind == ContractKind::Ensures)
        {
            let snippet = self.cg.source.slice(c.expr.span).trim();
            self.emit_trap_unless(
                &c.expr,
                TrapKind::Ensures,
                format!("ensures {snippet}"),
                c.span,
            );
        }
        self.in_ensures = false;
    }

    fn emit_block(&mut self, block: &Block) {
        self.push_scope();
        for stmt in &block.stmts {
            self.emit_stmt(stmt);
        }
        self.pop_scope();
    }

    fn emit_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::VarDecl { name, value, .. } => {
                let vt = wasm_val_type(self.expr_type(value));
                self.emit_expr(value);
                if let Some(vt) = vt {
                    let local = self.alloc_local(vt);
                    self.emit(Instruction::LocalSet(local));
                    self.bind_var(name.clone(), local);
                }
            }
            StmtKind::Assign { name, value, .. } => {
                let local = self.lookup_var(name);
                self.emit_expr(value);
                self.emit(Instruction::LocalSet(local));
            }
            StmtKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                self.emit_expr(cond);
                self.emit(Instruction::If(BlockType::Empty));
                self.block_depth += 1;
                self.emit_block(then_block);
                if let Some(eb) = else_branch {
                    self.emit(Instruction::Else);
                    match eb {
                        ElseBranch::Block(b) => self.emit_block(b),
                        ElseBranch::If(nested) => self.emit_stmt(nested),
                    }
                }
                self.block_depth -= 1;
                self.emit(Instruction::End);
            }
            StmtKind::ForRange {
                var_name,
                start,
                end,
                inclusive,
                body,
                ..
            } => self.emit_for_range(var_name, start, end, *inclusive, body),
            StmtKind::While { cond, body } => self.emit_loop_frame(Some(cond), body),
            StmtKind::Loop { body } => self.emit_loop_frame(None, body),
            StmtKind::Break => {
                let target = self.loops.last().unwrap().break_depth;
                self.emit(Instruction::Br(self.block_depth - target));
            }
            StmtKind::Continue => {
                let target = self.loops.last().unwrap().continue_depth;
                self.emit(Instruction::Br(self.block_depth - target));
            }
            StmtKind::Return(opt_expr) => {
                if let Some(expr) = opt_expr {
                    self.emit_expr(expr);
                    if let Some(ret_local) = self.result_local {
                        self.emit(Instruction::LocalSet(ret_local));
                        self.emit_ensures_checks();
                        self.emit(Instruction::LocalGet(ret_local));
                    }
                    self.emit(Instruction::Return);
                } else {
                    self.emit_ensures_checks();
                    self.emit(Instruction::Return);
                }
            }
            StmtKind::Assert { cond, message } => {
                let detail = match message {
                    Some(m) => m.clone(),
                    None => format!("assert {}", self.cg.source.slice(cond.span).trim()),
                };
                self.emit_trap_unless(cond, TrapKind::Assert, detail, stmt.span);
            }
            StmtKind::Expr(expr) => {
                let has_value = wasm_val_type(self.expr_type(expr)).is_some();
                self.emit_expr(expr);
                if has_value {
                    self.emit(Instruction::Drop);
                }
            }
        }
    }

    fn emit_for_range(
        &mut self,
        var_name: &str,
        start: &Expr,
        end: &Expr,
        inclusive: bool,
        body: &Block,
    ) {
        self.push_scope();
        let idx_local = self.alloc_local(ValType::I64);
        let end_local = self.alloc_local(ValType::I64);

        self.emit_expr(start);
        self.emit(Instruction::LocalSet(idx_local));
        self.emit_expr(end);
        self.emit(Instruction::LocalSet(end_local));
        self.bind_var(var_name.to_string(), idx_local);

        self.emit(Instruction::Block(BlockType::Empty));
        self.block_depth += 1;
        let break_depth = self.block_depth;

        self.emit(Instruction::Loop(BlockType::Empty));
        self.block_depth += 1;

        self.emit(Instruction::LocalGet(idx_local));
        self.emit(Instruction::LocalGet(end_local));
        self.emit(if inclusive {
            Instruction::I64GtS
        } else {
            Instruction::I64GeS
        });
        self.emit(Instruction::BrIf(1));

        self.emit(Instruction::Block(BlockType::Empty));
        self.block_depth += 1;
        let continue_depth = self.block_depth;

        self.loops.push(LoopTargets {
            break_depth,
            continue_depth,
        });

        self.emit_block(body);

        self.loops.pop();
        self.block_depth -= 1;
        self.emit(Instruction::End); // end continue block

        self.emit(Instruction::LocalGet(idx_local));
        self.emit(Instruction::I64Const(1));
        self.emit(Instruction::I64Add);
        self.emit(Instruction::LocalSet(idx_local));
        self.emit(Instruction::Br(0));

        self.block_depth -= 1;
        self.emit(Instruction::End); // end loop
        self.block_depth -= 1;
        self.emit(Instruction::End); // end break block
        self.pop_scope();
    }

    fn emit_loop_frame(&mut self, cond: Option<&Expr>, body: &Block) {
        self.emit(Instruction::Block(BlockType::Empty));
        self.block_depth += 1;
        let break_depth = self.block_depth;

        self.emit(Instruction::Loop(BlockType::Empty));
        self.block_depth += 1;
        let continue_depth = self.block_depth;

        self.loops.push(LoopTargets {
            break_depth,
            continue_depth,
        });

        if let Some(cond) = cond {
            self.emit_expr(cond);
            self.emit(Instruction::I32Eqz);
            self.emit(Instruction::BrIf(1));
        }

        self.emit_block(body);
        self.emit(Instruction::Br(0));

        self.loops.pop();
        self.block_depth -= 1;
        self.emit(Instruction::End); // end loop
        self.block_depth -= 1;
        self.emit(Instruction::End); // end block
    }

    fn emit_expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::IntLit(v) => self.emit(Instruction::I64Const(*v)),
            ExprKind::FloatLit(v) => self.emit(Instruction::F64Const((*v).into())),
            ExprKind::BoolLit(b) => self.emit(Instruction::I32Const(i32::from(*b))),
            ExprKind::StrLit(s) => {
                let ptr = self.cg.intern_string(s);
                self.emit(Instruction::I32Const(ptr));
            }
            ExprKind::ResultIdent => {
                let local = self
                    .result_local
                    .expect("result local must exist in ensures");
                self.emit(Instruction::LocalGet(local));
            }
            ExprKind::Ident(name) => {
                let local = self.lookup_var(name);
                self.emit(Instruction::LocalGet(local));
            }
            ExprKind::Unary { op, expr: inner } => match op {
                UnaryOp::Neg => match self.expr_type(inner) {
                    Type::I64 => {
                        self.emit(Instruction::I64Const(0));
                        self.emit_expr(inner);
                        self.emit(Instruction::I64Sub);
                    }
                    Type::F64 => {
                        self.emit_expr(inner);
                        self.emit(Instruction::F64Neg);
                    }
                    _ => unreachable!(),
                },
                UnaryOp::Not => {
                    self.emit_expr(inner);
                    self.emit(Instruction::I32Eqz);
                }
            },
            ExprKind::Binary { op, left, right } => self.emit_binary(*op, left, right),
            ExprKind::Call { args, .. } => match self.cg.checked.resolved_calls[&expr.id] {
                ResolvedCall::Builtin(builtin) => self.emit_builtin(builtin, args),
                ResolvedCall::UserFn(fn_idx) => {
                    for arg in args {
                        self.emit_expr(arg);
                    }
                    let wasm_idx = self.cg.user_fn_indices[fn_idx];
                    self.emit(Instruction::Call(wasm_idx));
                }
            },
            ExprKind::StructLit { fields, .. } => self.emit_struct_lit(expr.id, fields),
            ExprKind::FieldAccess { target, .. } => {
                let (sidx, field_pos) = self.cg.checked.resolved_fields[&expr.id];
                let fty = self.cg.checked.structs[sidx].fields[field_pos].1.clone();
                let offset = abi::struct_field_offset(field_pos) as u64;

                self.emit_expr(target);
                self.emit(match fty {
                    Type::I64 => Instruction::I64Load(mem_arg(offset, 3)),
                    Type::F64 => Instruction::F64Load(mem_arg(offset, 3)),
                    Type::Bool | Type::Str | Type::Struct(_) => {
                        Instruction::I32Load(mem_arg(offset, 2))
                    }
                    _ => unreachable!(),
                });
            }
        }
    }

    fn emit_binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr) {
        // Short-circuit boolean operators
        match op {
            BinaryOp::And => {
                self.emit_expr(left);
                self.emit(Instruction::If(BlockType::Result(ValType::I32)));
                self.block_depth += 1;
                self.emit_expr(right);
                self.emit(Instruction::Else);
                self.emit(Instruction::I32Const(0));
                self.block_depth -= 1;
                self.emit(Instruction::End);
                return;
            }
            BinaryOp::Or => {
                self.emit_expr(left);
                self.emit(Instruction::If(BlockType::Result(ValType::I32)));
                self.block_depth += 1;
                self.emit(Instruction::I32Const(1));
                self.emit(Instruction::Else);
                self.emit_expr(right);
                self.block_depth -= 1;
                self.emit(Instruction::End);
                return;
            }
            _ => {}
        }

        let lt = self.expr_type(left).clone();
        self.emit_expr(left);
        self.emit_expr(right);

        match (op, lt) {
            (BinaryOp::Add, Type::I64) => self.emit(Instruction::I64Add),
            (BinaryOp::Sub, Type::I64) => self.emit(Instruction::I64Sub),
            (BinaryOp::Mul, Type::I64) => self.emit(Instruction::I64Mul),
            (BinaryOp::Div, Type::I64) => self.emit(Instruction::I64DivS),
            (BinaryOp::Mod, Type::I64) => self.emit(Instruction::I64RemS),
            (BinaryOp::Eq, Type::I64) => self.emit(Instruction::I64Eq),
            (BinaryOp::Neq, Type::I64) => self.emit(Instruction::I64Ne),
            (BinaryOp::Lt, Type::I64) => self.emit(Instruction::I64LtS),
            (BinaryOp::Lte, Type::I64) => self.emit(Instruction::I64LeS),
            (BinaryOp::Gt, Type::I64) => self.emit(Instruction::I64GtS),
            (BinaryOp::Gte, Type::I64) => self.emit(Instruction::I64GeS),

            (BinaryOp::Add, Type::F64) => self.emit(Instruction::F64Add),
            (BinaryOp::Sub, Type::F64) => self.emit(Instruction::F64Sub),
            (BinaryOp::Mul, Type::F64) => self.emit(Instruction::F64Mul),
            (BinaryOp::Div, Type::F64) => self.emit(Instruction::F64Div),
            (BinaryOp::Eq, Type::F64) => self.emit(Instruction::F64Eq),
            (BinaryOp::Neq, Type::F64) => self.emit(Instruction::F64Ne),
            (BinaryOp::Lt, Type::F64) => self.emit(Instruction::F64Lt),
            (BinaryOp::Lte, Type::F64) => self.emit(Instruction::F64Le),
            (BinaryOp::Gt, Type::F64) => self.emit(Instruction::F64Gt),
            (BinaryOp::Gte, Type::F64) => self.emit(Instruction::F64Ge),

            (BinaryOp::Eq, Type::Bool) => self.emit(Instruction::I32Eq),
            (BinaryOp::Neq, Type::Bool) => self.emit(Instruction::I32Ne),

            (BinaryOp::Add, Type::Str) => {
                self.emit(Instruction::Call(self.cg.intrinsics.str_concat))
            }
            (BinaryOp::Eq, Type::Str) => self.emit(Instruction::Call(self.cg.intrinsics.str_eq)),
            (BinaryOp::Neq, Type::Str) => {
                self.emit(Instruction::Call(self.cg.intrinsics.str_eq));
                self.emit(Instruction::I32Eqz);
            }
            _ => unreachable!("unsupported binary op in codegen"),
        }
    }

    fn emit_struct_lit(&mut self, expr_id: ExprId, fields: &[(String, Span, Expr)]) {
        let sidx = self.cg.checked.resolved_structs[&expr_id];
        let field_count = self.cg.checked.structs[sidx].fields.len();
        let byte_size = abi::struct_byte_size(field_count);
        let ptr_local = self.alloc_local(ValType::I32);

        self.emit(Instruction::I32Const(byte_size));
        self.emit(Instruction::Call(self.cg.intrinsics.alloc));
        self.emit(Instruction::LocalSet(ptr_local));

        for (fname, _, fexpr) in fields {
            let field_pos = self.cg.checked.structs[sidx]
                .field_index(fname)
                .expect("checked struct literal field must exist");
            let fty = self.cg.checked.structs[sidx].fields[field_pos].1.clone();
            let offset = abi::struct_field_offset(field_pos) as u64;

            self.emit(Instruction::LocalGet(ptr_local));
            self.emit_expr(fexpr);
            self.emit(match fty {
                Type::I64 => Instruction::I64Store(mem_arg(offset, 3)),
                Type::F64 => Instruction::F64Store(mem_arg(offset, 3)),
                Type::Bool | Type::Str | Type::Struct(_) => {
                    Instruction::I32Store(mem_arg(offset, 2))
                }
                _ => unreachable!(),
            });
        }
        self.emit(Instruction::LocalGet(ptr_local));
    }

    fn emit_builtin(&mut self, builtin: Builtin, args: &[Expr]) {
        match builtin {
            Builtin::Print => {
                self.emit_expr(&args[0]);
                self.emit(Instruction::Call(self.cg.imports.io_print.unwrap()));
            }
            Builtin::Println => {
                self.emit_expr(&args[0]);
                self.emit(Instruction::Call(self.cg.imports.io_println.unwrap()));
            }
            Builtin::ClockNowMs => {
                self.emit(Instruction::Call(self.cg.imports.clock_now_ms.unwrap()));
            }
            Builtin::RandNext => {
                self.emit(Instruction::Call(self.cg.imports.rand_i64.unwrap()));
            }
            Builtin::Len => {
                self.emit_expr(&args[0]);
                self.emit(Instruction::I32Load(mem_arg(0, 2)));
                self.emit(Instruction::I64ExtendI32U);
            }
            Builtin::CastInt => {
                self.emit_expr(&args[0]);
                self.emit(Instruction::I64TruncSatF64S);
            }
            Builtin::CastFloat => {
                self.emit_expr(&args[0]);
                self.emit(Instruction::F64ConvertI64S);
            }
            Builtin::CastString => match self.expr_type(&args[0]) {
                Type::I64 => {
                    self.emit_expr(&args[0]);
                    self.emit(Instruction::Call(self.cg.intrinsics.str_from_i64));
                }
                Type::Bool => {
                    self.emit_expr(&args[0]);
                    let t_ptr = self.cg.true_str_ptr;
                    let f_ptr = self.cg.false_str_ptr;
                    self.emit(Instruction::If(BlockType::Result(ValType::I32)));
                    self.emit(Instruction::I32Const(t_ptr));
                    self.emit(Instruction::Else);
                    self.emit(Instruction::I32Const(f_ptr));
                    self.emit(Instruction::End);
                }
                Type::Str => self.emit_expr(&args[0]),
                _ => unreachable!(),
            },
            Builtin::Abs => {
                let tmp = self.alloc_local(ValType::I64);
                self.emit_expr(&args[0]);
                self.emit(Instruction::LocalTee(tmp));
                self.emit(Instruction::I64Const(0));
                self.emit(Instruction::I64LtS);
                self.emit(Instruction::If(BlockType::Result(ValType::I64)));
                self.emit(Instruction::I64Const(0));
                self.emit(Instruction::LocalGet(tmp));
                self.emit(Instruction::I64Sub);
                self.emit(Instruction::Else);
                self.emit(Instruction::LocalGet(tmp));
                self.emit(Instruction::End);
            }
            Builtin::Min => self.emit_minmax(args, Instruction::I64LtS),
            Builtin::Max => self.emit_minmax(args, Instruction::I64GtS),
        }
    }

    fn emit_minmax(&mut self, args: &[Expr], cmp: Instruction<'static>) {
        let a = self.alloc_local(ValType::I64);
        let b = self.alloc_local(ValType::I64);
        self.emit_expr(&args[0]);
        self.emit(Instruction::LocalSet(a));
        self.emit_expr(&args[1]);
        self.emit(Instruction::LocalSet(b));
        self.emit(Instruction::LocalGet(a));
        self.emit(Instruction::LocalGet(b));
        self.emit(Instruction::LocalGet(a));
        self.emit(Instruction::LocalGet(b));
        self.emit(cmp);
        self.emit(Instruction::Select);
    }

    fn finish(self) -> Function {
        let mut grouped: Vec<(u32, ValType)> = Vec::new();
        for vt in self.extra_locals {
            if let Some(last) = grouped.last_mut()
                && last.1 == vt
            {
                last.0 += 1;
                continue;
            }
            grouped.push((1, vt));
        }
        let mut func = Function::new(grouped);
        for inst in &self.insts {
            func.instruction(inst);
        }
        func.instruction(&Instruction::End);
        func
    }
}

#[cfg(test)]
mod tests {
    use crate::span::SourceFile;

    #[test]
    fn postconditions_keep_parameter_types_on_void_return() {
        let source = SourceFile::new(
            "contracts.swt",
            r#"
module contracts

pub def check_positive(x: int)
    ensures x > 0
{
    val x = true
    if x {
        return
    }
}
"#,
        );

        crate::check_and_compile(&source)
            .expect("postcondition must use the int parameter shadowed by the bool local");
    }
}
