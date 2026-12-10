//! 32-bit x86 code generation for function hooks: the `jmp rel32` written over a function's start, and the
//! relocation of the instructions it covers into a trampoline. Pure byte-buffer code, tested on any host.
//!
//! In a 32-bit process every address is in `rel32` reach, so the hook jump goes straight to the detour (no relay)
//! and the trampoline can live anywhere. `iced-x86`'s block encoder re-targets relative `jmp`/`jcc`/`call`/`loop`
//! for the new address and widens short branches as needed.

use iced_x86::{
    BlockEncoder, BlockEncoderOptions, Code, Decoder, DecoderOptions, Instruction,
    InstructionBlock, Mnemonic, OpKind,
};

pub const JMP_LEN: usize = 5;

/// `jmp rel32` placed at `from`, jumping to `to`.
pub fn jmp_rel32(from: u32, to: u32) -> [u8; JMP_LEN] {
    let d = to
        .wrapping_sub(from.wrapping_add(JMP_LEN as u32))
        .to_le_bytes();
    [0xE9, d[0], d[1], d[2], d[3]]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relocated {
    /// Trampoline code for its address: the copied instructions re-encoded, then a jump back to `src + consumed`
    /// (left out when the last copied instruction is a `jmp` or `ret`).
    pub code: Vec<u8>,
    /// Whole instructions of the original covered, at least the requested minimum.
    pub consumed: usize,
}

/// Relocates the first instructions of the function at `src` (whose bytes start `code`) to run at `dst`, copying
/// whole instructions until `min_len` bytes are covered.
///
/// Refuses when the bytes don't decode, the function ends (`ret`, `jmp`, trap) before `min_len`, or a copied
/// branch lands inside the copied range other than at an instruction start (it would see the hook jump). Jumps
/// from later code back into the covered bytes can't be seen here: look at the function before hooking it.
pub fn relocate(code: &[u8], src: u32, dst: u32, min_len: usize) -> Result<Relocated, String> {
    let mut dec = Decoder::with_ip(32, code, u64::from(src), DecoderOptions::NONE);
    let mut instrs: Vec<Instruction> = Vec::new();
    let mut consumed = 0usize;
    let mut ends_flow = false;
    while consumed < min_len {
        if !dec.can_decode() {
            return Err(format!("ran out of bytes after {consumed} of {min_len}"));
        }
        let ins = dec.decode();
        if ins.is_invalid() {
            return Err(format!("undecodable instruction at +{consumed:#x}"));
        }
        let m = ins.mnemonic();
        if matches!(
            m,
            Mnemonic::Int3
                | Mnemonic::Int1
                | Mnemonic::Ud0
                | Mnemonic::Ud1
                | Mnemonic::Ud2
                | Mnemonic::Hlt
        ) {
            return Err(format!(
                "trap instruction ({m:?}) at +{consumed:#x}: not a function start"
            ));
        }
        consumed += ins.len();
        ends_flow = matches!(
            m,
            Mnemonic::Ret | Mnemonic::Retf | Mnemonic::Iret | Mnemonic::Iretd | Mnemonic::Jmp
        );
        instrs.push(ins);
        if ends_flow && consumed < min_len {
            return Err(format!(
                "function ends after {consumed} bytes, the hook needs {min_len}"
            ));
        }
    }
    let end = u64::from(src) + consumed as u64;
    for ins in &instrs {
        let branch = (0..ins.op_count())
            .any(|i| matches!(ins.op_kind(i), OpKind::NearBranch16 | OpKind::NearBranch32));
        let t = ins.near_branch_target();
        if branch && t > u64::from(src) && t < end && !instrs.iter().any(|i| i.ip() == t) {
            return Err(format!(
                "branch at +{:#x} into the middle of a copied instruction",
                ins.ip() - u64::from(src)
            ));
        }
    }
    if !ends_flow {
        instrs.push(Instruction::with_branch(Code::Jmp_rel32_32, end).map_err(|e| e.to_string())?);
    }
    let res = BlockEncoder::encode(
        32,
        InstructionBlock::new(&instrs, u64::from(dst)),
        BlockEncoderOptions::NONE,
    )
    .map_err(|e| format!("re-encoding for {dst:#x}: {e}"))?;
    Ok(Relocated {
        code: res.code_buffer,
        consumed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: u32 = 0x0049_0F10;
    const DST: u32 = 0x1234_0000;

    fn decode_all(code: &[u8], ip: u32) -> Vec<Instruction> {
        let mut d = Decoder::with_ip(32, code, u64::from(ip), DecoderOptions::NONE);
        let mut v = Vec::new();
        while d.can_decode() {
            v.push(d.decode());
        }
        v
    }

    #[test]
    fn jmp_reaches_both_ways() {
        for (from, to) in [(SRC, DST), (DST, SRC), (0xFFFF_FFF0, 0x10)] {
            let j = jmp_rel32(from, to);
            assert_eq!(decode_all(&j, from)[0].near_branch_target(), u64::from(to));
        }
    }

    #[test]
    fn debug_prologue() {
        // push ebp; mov ebp, esp; sub esp, 8; push esi
        let code = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08, 0x56];
        let r = relocate(&code, SRC, DST, JMP_LEN).unwrap();
        assert_eq!(r.consumed, 6);
        assert_eq!(&r.code[..6], &code[..6]);
        let ins = decode_all(&r.code, DST);
        assert_eq!(ins.last().unwrap().near_branch_target(), u64::from(SRC + 6));
    }

    #[test]
    fn thunk_is_retargeted() {
        // The debug build's incremental-link thunks: jmp rel32 to the body.
        let body = 0x0049_0BB0u32;
        let code = jmp_rel32(0x0040_1AD7, body);
        let r = relocate(&code, 0x0040_1AD7, DST, JMP_LEN).unwrap();
        assert_eq!(r.consumed, 5);
        let ins = decode_all(&r.code, DST);
        assert_eq!(ins.len(), 1, "no jump back after a jmp");
        assert_eq!(ins[0].near_branch_target(), u64::from(body));
    }

    #[test]
    fn call_in_prologue_is_retargeted() {
        // call 0x62B276 (_RTC_CheckEsp) as the first instruction.
        let mut code = vec![0xE8];
        code.extend_from_slice(&0x0062_B276u32.wrapping_sub(SRC + 5).to_le_bytes());
        code.push(0xC3);
        let r = relocate(&code, SRC, DST, JMP_LEN).unwrap();
        let ins = decode_all(&r.code, DST);
        assert_eq!(ins[0].mnemonic(), Mnemonic::Call);
        assert_eq!(ins[0].near_branch_target(), 0x0062_B276);
        assert_eq!(ins[1].near_branch_target(), u64::from(SRC + 5));
    }

    #[test]
    fn short_jcc_widened() {
        // test eax, eax; jne +0x18 (outside the copied range); nop
        let code = [0x85, 0xC0, 0x75, 0x18, 0x90, 0x90];
        let r = relocate(&code, SRC, DST, JMP_LEN).unwrap();
        let ins = decode_all(&r.code, DST);
        assert_eq!(ins[1].mnemonic(), Mnemonic::Jne);
        assert_eq!(ins[1].near_branch_target(), u64::from(SRC + 4 + 0x18));
    }

    #[test]
    fn refuses_short_and_inner_branches() {
        assert!(relocate(&[0xC3, 0, 0, 0, 0], SRC, DST, JMP_LEN).is_err());
        assert!(relocate(&[0xCC, 0, 0, 0, 0], SRC, DST, JMP_LEN).is_err());
        // jne to +1 (inside the 2-byte jne itself... the middle of nothing): eb 01 is jmp, so use 75 FF (to +1)
        assert!(relocate(&[0x75, 0xFF, 0x90, 0x90, 0x90, 0x90], SRC, DST, JMP_LEN).is_err());
        assert!(relocate(&[0x55], SRC, DST, JMP_LEN).is_err());
    }
}
