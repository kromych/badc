
ssa_fp_compare_nan.aarch64:	file format elf64-littleaarch64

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
               	movi	d1, #0000000000000000
               	fdiv	d0, d1, d1
               	fcmpe	d0, d1
               	cset	x0, mi
               	orr	x1, x0, #0x2
               	fcmpe	d0, d1
               	csel	x0, x1, x0, gt
               	orr	x1, x0, #0x4
               	fcmpe	d0, d1
               	csel	x0, x1, x0, ls
               	orr	x1, x0, #0x8
               	fcmpe	d0, d1
               	csel	x0, x1, x0, ge
               	orr	x1, x0, #0x10
               	fcmp	d0, d1
               	csel	x0, x1, x0, eq
               	fcmp	d0, d1
               	orr	x2, x0, #0x20
               	csel	x0, x0, x2, ne
               	orr	x1, x0, #0x40
               	fcmpe	d0, d0
               	csel	x0, x1, x0, mi
               	orr	x1, x0, #0x80
               	fcmp	d0, d0
               	csel	x1, x1, x0, eq
               	cbz	x1, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
