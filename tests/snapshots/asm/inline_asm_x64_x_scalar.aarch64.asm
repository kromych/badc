
inline_asm_x64_x_scalar.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x20
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x0, sp, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	q1, [x0]
               	fadd	v1.4s, v0.4s, v1.4s
               	fmov	d0, #8.00000000
               	str	d0, [sp, #0x10]
               	ldr	d2, [sp, #0x10]
               	fcmp	d2, d0
               	mov	x1, #0x1                // =1
               	b.ne	<addr>
               	ldr	d0, [sp, #0x18]
               	fmov	d2, #2.00000000
               	fcmp	d0, d2
               	cset	x1, ne
               	fmov	s0, #8.00000000
               	str	s0, [sp, #0x8]
               	ldr	s2, [sp, #0x8]
               	fcmp	s2, s0
               	mov	x0, #0x1                // =1
               	b.ne	<addr>
               	ldr	s0, [sp, #0xc]
               	fmov	s2, #2.00000000
               	fcmp	s0, s2
               	cset	x2, ne
               	add	x1, x1, x2
               	fmov	s0, s1
               	fmov	s2, #11.00000000
               	fcmp	s0, s2
               	b.ne	<addr>
               	mov	s0, v1.s[3]
               	mov	x16, #0x42300000        // =1110441984
               	fmov	s1, w16
               	fcmp	s0, s1
               	cset	x0, ne
               	add	x0, x1, x0
               	cmp	w0, #0x0
               	mov	x17, #0x2a              // =42
               	csel	x0, x0, x17, ne
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, x0
               	b	<addr>
