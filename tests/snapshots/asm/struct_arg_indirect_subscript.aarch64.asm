
struct_arg_indirect_subscript.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0xa0
               	mov	x2, #0x0                // =0
               	str	x2, [sp, #0x18]
               	mov	x0, #0x1                // =1
               	stp	x0, x2, [sp, #0x20]
               	mov	x1, #0x2                // =2
               	stp	x1, x0, [sp, #0x30]
               	mov	x3, #0x3                // =3
               	stp	x3, x1, [sp, #0x40]
               	mov	x0, #0x4                // =4
               	stp	x0, x3, [sp, #0x50]
               	mov	x3, #0x5                // =5
               	stp	x3, x0, [sp, #0x60]
               	mov	x1, #0x6                // =6
               	stp	x1, x3, [sp, #0x70]
               	mov	x4, #0x7                // =7
               	stp	x4, x1, [sp, #0x80]
               	mov	x1, #0x8                // =8
               	stp	x1, x4, [sp, #0x90]
               	add	x4, sp, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x4]
               	ldr	d2, [x1]
               	fmov	d0, #4.00000000
               	ldr	d3, [x1, #0x8]
               	fmov	d1, #2.00000000
               	fmul	d3, d3, d1
               	fmadd	d3, d2, d0, d3
               	fmov	d2, #1.00000000
               	fadd	d4, d3, d2
               	fmov	d3, #11.50000000
               	fcmp	d4, d3
               	b.eq	<addr>
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x90
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x0]
               	ldp	d4, d5, [sp, #0x8]
               	fmul	d1, d5, d1
               	fmadd	d0, d4, d0, d1
               	fadd	d0, d0, d2
               	fcmp	d0, d3
               	b.eq	<addr>
               	mov	x0, x3
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x2
               	add	sp, sp, #0xa0
               	ldp	x29, x30, [sp], #0x10
               	ret
