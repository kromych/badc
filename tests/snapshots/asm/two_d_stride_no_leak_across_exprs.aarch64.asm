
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
               	mov	x0, #0x0                // =0
               	fmov	s0, #0.25000000
               	sub	x1, x29, #0x100
               	scvtf	s1, x0
               	fmul	s1, s1, s0
               	str	s1, [x1, x0, lsl #2]
               	add	x2, x0, #0x1
               	scvtf	s1, x2
               	fmul	s1, s1, s0
               	str	s1, [x1, x2, lsl #2]
               	add	x2, x0, #0x2
               	scvtf	s1, x2
               	fmul	s1, s1, s0
               	str	s1, [x1, x2, lsl #2]
               	add	x2, x0, #0x3
               	scvtf	s1, x2
               	fmul	s1, s1, s0
               	str	s1, [x1, x2, lsl #2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x40
               	b.lt	<addr>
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
