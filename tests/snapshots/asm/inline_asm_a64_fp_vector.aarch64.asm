
inline_asm_a64_fp_vector.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x16, #0x41a80000        // =1101529088
               	dup	v0.4s, w16
               	fadd	v0.4s, v0.4s, v0.4s
               	fmov	w0, s0
               	str	w0, [sp, #0x8]
               	mov	x16, #0x42280000        // =1109917696
               	fmov	s0, w16
               	ldr	s1, [sp, #0x8]
               	fcmp	s1, s0
               	mov	x16, #0x2a              // =42
               	csel	x0, x16, xzr, eq
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
