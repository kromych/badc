
volatile_param_classes.aarch64:	file format elf64-littleaarch64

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

<half>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	s0, [sp, #0x8]
               	ldr	s0, [sp, #0x8]
               	fcvt	d0, s0
               	fmov	d1, #0.50000000
               	fmul	d0, d0, d1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	add	x0, sp, #0x30
               	stp	xzr, xzr, [x0]
               	fmov	d0, #1.50000000
               	mov	x1, #0x1                // =1
               	str	d0, [sp, #0x8]
               	ldr	d0, [sp, #0x30]
               	str	d0, [sp]
               	ldr	d0, [sp]
               	ldr	d1, [sp, #0x8]
               	fadd	d0, d0, d1
               	str	d0, [sp, #0x30]
               	fmov	d0, #2.50000000
               	str	d0, [sp, #0x18]
               	ldr	d0, [sp, #0x30]
               	str	d0, [sp, #0x10]
               	ldr	d0, [sp, #0x10]
               	ldr	d1, [sp, #0x18]
               	fadd	d0, d0, d1
               	str	d0, [sp, #0x30]
               	fmov	d0, #3.50000000
               	str	d0, [sp, #0x28]
               	ldr	d0, [sp, #0x30]
               	str	d0, [sp, #0x20]
               	ldr	d0, [sp, #0x20]
               	ldr	d1, [sp, #0x28]
               	fadd	d0, d0, d1
               	str	d0, [sp, #0x30]
               	ldr	d0, [sp, #0x30]
               	fmov	d1, #7.50000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	fmov	s0, #5.00000000
               	bl	<addr>
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
