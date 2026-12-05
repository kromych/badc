
two_d_stride_no_leak_across_exprs.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x100
               	mov	x1, #0x100              // =256
               	sub	x2, x29, #0x100
               	mov	x0, #0x0                // =0
               	mov	x16, #0x100000000       // =4294967296
               	dup	v0.2d, x16
               	mov	x3, #0x2                // =2
               	movk	x3, #0x3, lsl #32
               	mov	v0.d[1], x3
               	movi	v1.4s, #0x4
               	fmov	s2, #0.25000000
               	scvtf	v3.4s, v0.4s
               	fmul	v3.4s, v3.4s, v2.s[0]
               	add	x3, x2, x0
               	str	q3, [x3]
               	add	v0.4s, v0.4s, v1.4s
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	ldur	s0, [x29, #-0xe0]
               	fmov	s1, #2.00000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #0x42c60000        // =1120272384
               	fmov	s0, w16
               	stur	s0, [x29, #-0x100]
               	ldur	s1, [x29, #-0x100]
               	fcmp	s1, s0
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
