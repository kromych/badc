
libc_math_ilogb_zero_and_nan.aarch64:	file format elf64-littleaarch64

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
               	str	x20, [sp, #-0x60]!
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	str	xzr, [sp, #0x30]
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	fcvt	d1, s0
               	str	d1, [sp, #0x38]
               	str	wzr, [sp, #0x40]
               	str	s0, [sp, #0x48]
               	stp	xzr, xzr, [sp, #0x10]
               	mov	x0, #0x7fff800000000000 // =9223231299366420480
               	stp	xzr, x0, [sp, #0x20]
               	ldr	d0, [sp, #0x30]
               	bl	<addr>
               	sxtw	x0, w0
               	mov	x17, #-0x7fffffff       // =-2147483647
               	cmp	x0, x17
               	cset	x20, ne
               	ldr	d0, [sp, #0x38]
               	bl	<addr>
               	sxtw	x0, w0
               	mov	x17, #0x7fffffff        // =2147483647
               	cmp	x0, x17
               	cset	x0, ne
               	orr	x20, x20, x0, lsl #1
               	ldr	s0, [sp, #0x40]
               	bl	<addr>
               	sxtw	x0, w0
               	mov	x17, #-0x7fffffff       // =-2147483647
               	cmp	x0, x17
               	cset	x0, ne
               	orr	x20, x20, x0, lsl #2
               	ldr	s0, [sp, #0x48]
               	bl	<addr>
               	sxtw	x0, w0
               	mov	x17, #0x7fffffff        // =2147483647
               	cmp	x0, x17
               	cset	x0, ne
               	orr	x20, x20, x0, lsl #3
               	add	x7, sp, #0x10
               	ldr	q0, [x7]
               	bl	<addr>
               	sxtw	x0, w0
               	mov	x17, #-0x7fffffff       // =-2147483647
               	cmp	x0, x17
               	cset	x0, ne
               	orr	x20, x20, x0, lsl #4
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	sxtw	x0, w0
               	mov	x17, #0x7fffffff        // =2147483647
               	cmp	x0, x17
               	cset	x0, ne
               	orr	x0, x20, x0, lsl #5
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x20, [sp], #0x60
               	ret
