
hfa_param_interleave.aarch64:	file format elf64-littleaarch64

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

<sum>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	ldr	s19, [x29, #0x10]
               	fadd	s0, s0, s1
               	fadd	s0, s0, s2
               	fadd	s0, s0, s3
               	fadd	s0, s0, s4
               	fadd	s0, s0, s5
               	fadd	s0, s0, s6
               	fadd	s0, s0, s7
               	fadd	s0, s0, s19
               	and	x1, x0, #0xff
               	ubfx	x2, x0, #8, #8
               	add	x1, x1, x2
               	ubfx	x2, x0, #16, #8
               	add	x1, x1, x2
               	ubfx	x0, x0, #24, #8
               	add	x0, x1, x0
               	scvtf	s1, x0
               	fadd	s0, s0, s1
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	add	x0, sp, #0x18
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w16, [x1]
               	str	w16, [x0]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	fmov	s19, #9.50000000
               	ldp	s0, s1, [x1]
               	ldp	s2, s3, [x2]
               	ldp	s4, s5, [x3]
               	ldp	s6, s7, [x4]
               	str	d19, [sp]
               	ldr	w0, [x0]
               	bl	<addr>
               	mov	x16, #0x425e0000        // =1113456640
               	fmov	s1, w16
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	movi	d0, #0000000000000000
               	fmov	s1, #0.25000000
               	add	x0, sp, #0x18
               	str	d1, [sp]
               	fmov	d1, d0
               	fmov	d7, d0
               	fmov	d6, d0
               	fmov	d5, d0
               	fmov	d4, d0
               	fmov	d3, d0
               	fmov	d2, d0
               	ldr	w0, [x0]
               	bl	<addr>
               	mov	x16, #0x41240000        // =1092878336
               	fmov	s1, w16
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
