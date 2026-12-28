
parameter_passed_on_by_a_floating_point_function.aarch64:	file format elf64-littleaarch64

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

<shared>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x20, x0
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, x20
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret

<via_fp>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0x1c8              // =456
               	bl	<addr>
               	sxtw	x0, w0
               	scvtf	d0, x0
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	d8, [sp, #-0x30]!
               	str	x20, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x0, #0x7b               // =123
               	bl	<addr>
               	mov	x20, x0
               	mov	x0, #0x1c8              // =456
               	bl	<addr>
               	fmov	d8, d0
               	fcvtzs	x2, d8
               	mov	x1, x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w20, #0x7b
               	mov	x0, #0x0                // =0
               	b.ne	<addr>
               	fcvtzs	x0, d8
               	cmp	x0, #0x1c8
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp, #0x10]
               	ldr	d8, [sp], #0x30
               	ret
