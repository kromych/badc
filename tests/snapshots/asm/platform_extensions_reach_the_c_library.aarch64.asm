
platform_extensions_reach_the_c_library.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x90
               	movi	d0, #0000000000000000
               	add	x0, sp, #0x38
               	add	x1, sp, #0x40
               	bl	<addr>
               	movi	d0, #0000000000000000
               	add	x0, sp, #0x48
               	add	x1, sp, #0x50
               	bl	<addr>
               	add	x7, sp, #0x20
               	stp	xzr, xzr, [sp, #0x20]
               	ldr	q0, [x7]
               	mov	x0, sp
               	add	x1, sp, #0x10
               	bl	<addr>
               	ldr	d0, [sp, #0x38]
               	mov	x0, #0x0                // =0
               	fmov	d17, x0
               	fcmp	d0, d17
               	b.ne	<addr>
               	ldr	d0, [sp, #0x40]
               	fmov	d1, #1.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	s0, [sp, #0x48]
               	movi	d1, #0000000000000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	s0, [sp, #0x50]
               	fmov	s1, #1.00000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	mov	x7, sp
               	add	x1, sp, #0x20
               	stp	x0, x0, [sp, #0x20]
               	ldr	q0, [x7]
               	ldr	q1, [x1]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x7, sp, #0x10
               	add	x0, sp, #0x20
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x20]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x58
               	stp	xzr, xzr, [x0]
               	stp	xzr, xzr, [x0, #0x10]
               	stp	xzr, xzr, [x0, #0x20]
               	str	xzr, [x0, #0x30]
               	mov	x1, #0x46               // =70
               	str	w1, [sp, #0x6c]
               	mov	x1, #0x2                // =2
               	str	w1, [sp, #0x64]
               	bl	<addr>
               	mov	x17, #0x5180            // =20864
               	movk	x17, #0x1, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
